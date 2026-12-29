//! Dynamics processor: level or transient shaping, one detector per channel.

use crate::compiled_patch::CompiledConstruction;
use crate::dynamics_processor::DynamicsProcessor;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// Sidechain and nine shaping controls, after the audio channels.
const CONTROL_INPUTS: usize = 10;
/// Time constants before the first control sample replaces them.
pub(in crate::graph_processor) const INITIAL_ATTACK_MS: f64 = 5.0;
pub(in crate::graph_processor) const INITIAL_RELEASE_MS: f64 = 50.0;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == step.output_buffers.len() + CONTROL_INPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Dynamics {
        mode,
        detection,
        topology,
    } = &context.node.construction
    else {
        context.construction_mismatch()
    };
    let processors = (0..context.node.widest_output_channel_count())
        .map(|_| {
            let mut processor = DynamicsProcessor::new(
                context.sample_rate as f64,
                INITIAL_ATTACK_MS,
                INITIAL_RELEASE_MS,
            );
            processor.set_mode(*mode);
            processor.set_detection(*detection);
            processor.set_topology(*topology);
            processor
        })
        .collect();
    Box::new(DynamicsStepExecutor { processors })
}

struct DynamicsStepExecutor {
    processors: Box<[crate::dynamics_processor::DynamicsProcessor]>,
}

impl PreparedStepExecutor for DynamicsStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_dynamics_processors(
            &mut self.processors,
            &mut process_context,
            step.connected_inputs[step.output_buffers.len()],
        );
    }

    fn reset_voice(&mut self) {
        for processor in self.processors.iter_mut() {
            processor.reset();
        }
    }
}
