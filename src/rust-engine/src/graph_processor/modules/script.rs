//! Script: a user's Rhai program run once per block.
//!
//! Scripts take memory as they run, so each has a pool of its own from `bind` on.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::compiled_patch::{
    CompiledConstruction, CompiledNode, CompiledPatch, CompiledScriptLanguage,
};
use crate::graph::SignalType;
use crate::graph_processor::audio_arena::AudioArena;
use crate::graph_processor::event_queue::PreparedEventQueues;
use crate::graph_processor::module_runtime::{
    ModuleBindContext, ModuleRuntime, rejected_inside_poly,
};
use crate::graph_processor::processing;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::live_script::LiveScript;
use crate::script::{
    RhaiScriptRuntime, ScriptExecutionError, ScriptModuleState, ScriptRuntimeLimits,
};
use crate::script_report::ScriptReport;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_every_shape,
    supports_poly_child_step: rejected_inside_poly,
    bind,
};

/// A script definition declares its own ports.
fn supports_every_shape(_: &RenderStep) -> bool {
    true
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Script { language, source } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(ScriptStepExecutor {
        script: LiveScript::new(
            context.node.id.as_str(),
            compile_runtime(context.node, *language, source),
        ),
    })
}

/// Compile `source` against the output ports that `node` declares.
pub(in crate::graph_processor) fn compile_runtime(
    node: &CompiledNode,
    language: CompiledScriptLanguage,
    source: &str,
) -> RhaiScriptRuntime {
    let outputs = |wanted: SignalType| -> Vec<String> {
        node.output_port_names
            .iter()
            .zip(node.output_port_types.iter())
            .filter(|(_, signal_type)| **signal_type == wanted)
            .map(|(name, _)| name.clone())
            .collect()
    };
    match language {
        CompiledScriptLanguage::Rhai => RhaiScriptRuntime::compile_with_output_ports(
            source,
            ScriptRuntimeLimits::default(),
            outputs(SignalType::Event),
            outputs(SignalType::Control),
        ),
    }
    .unwrap_or_else(|error| {
        panic!(
            "script module {} failed to prepare: {error}",
            node.id.as_str()
        )
    })
}

struct ScriptStepExecutor {
    script: LiveScript,
}

impl PreparedStepExecutor for ScriptStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let is_done = self.script.run(&mut |runtime, state| {
            process_script_step(
                context.arena,
                runtime,
                state,
                context.event_queues,
                step,
                context.frames,
                context.compiled,
            )
        });
        if !is_done {
            for &buffer in step.output_buffers.iter() {
                context.arena.clear(buffer, context.frames);
            }
        }
    }

    fn script_report(&self) -> Option<Arc<ScriptReport>> {
        Some(self.script.report())
    }

    fn reset_voice(&mut self) {
        self.script.forget_state();
    }
}

pub(in crate::graph_processor) fn process_script_step(
    arena: &mut AudioArena,
    runtime: &mut RhaiScriptRuntime,
    script_state: &mut ScriptModuleState,
    event_queues: &mut PreparedEventQueues,
    step: &RenderStep,
    frames: usize,
    compiled: &CompiledPatch,
) -> Result<(), ScriptExecutionError> {
    let node = &compiled.nodes()[step.module_index];
    let mut controls = BTreeMap::new();
    let mut input_buffer = 0;
    for (name, span) in node
        .input_port_names
        .iter()
        .zip(node.input_port_spans.iter())
    {
        if span.channel_count > 0 {
            controls.insert(
                name.clone(),
                arena.sample(step.input_buffers[input_buffer], 0),
            );
            input_buffer += span.channel_count;
        }
    }
    let mut events = Vec::new();
    for queue_id in step.event_inputs.iter() {
        if let Some(queue) = event_queues.queue_ref(queue_id.0) {
            events.extend_from_slice(queue.events());
        }
    }
    let rendered =
        processing::process_script_state(runtime, script_state, &events, controls, frames)?;
    let mut output_buffer = 0;
    let mut event_output = 0;
    for (name, span) in node
        .output_port_names
        .iter()
        .zip(node.output_port_spans.iter())
    {
        if span.channel_count > 0 {
            let samples = rendered.control.get(name);
            for channel in 0..span.channel_count {
                let buffer = step.output_buffers[output_buffer + channel];
                for frame in 0..frames {
                    arena.set_sample(
                        buffer,
                        frame,
                        samples
                            .and_then(|samples| samples.get(frame))
                            .copied()
                            .unwrap_or(0.0),
                    );
                }
            }
            output_buffer += span.channel_count;
        } else {
            if let Some(output_events) = rendered.event_ports.get(name)
                && let Some(queue) = event_queues.queue_mut(step.event_outputs[event_output].0)
            {
                for event in output_events {
                    let _ = queue.push_at(event.event.clone(), event.frame_offset);
                }
            }
            event_output += 1;
        }
    }
    Ok(())
}
