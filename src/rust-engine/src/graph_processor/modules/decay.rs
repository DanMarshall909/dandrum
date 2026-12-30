//! Decay: a triggered one-shot falling envelope.

use crate::compiled_patch::CompiledConstruction;
use crate::decay::DecayEnvelope;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == 1 && step.output_buffers.len() == 1 && step.event_inputs.len() == 1
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Decay { curve } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(DecayStepExecutor {
        envelope: DecayEnvelope::new(*curve),
        sample_rate: context.sample_rate,
    })
}

struct DecayStepExecutor {
    envelope: DecayEnvelope,
    sample_rate: f32,
}

impl PreparedStepExecutor for DecayStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let events = context
            .event_queues
            .queue_ref(step.event_inputs[0].0)
            .map_or(&[][..], |queue| queue.events());
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_decay_state(
            &mut self.envelope,
            self.sample_rate,
            &mut process_context,
            events,
        );
    }

    fn reset_voice(&mut self) {
        self.envelope.reset();
    }
}
