//! Multiply: multiplies two audio signals channel by channel.

use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// Each output channel has an audio input and its own audio-rate gain.
const INPUTS_PER_OUTPUT: usize = 2;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == step.output_buffers.len() * INPUTS_PER_OUTPUT
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(MultiplyStepExecutor)
}

struct MultiplyStepExecutor;

impl PreparedStepExecutor for MultiplyStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_gain(&mut process_context);
    }
}
