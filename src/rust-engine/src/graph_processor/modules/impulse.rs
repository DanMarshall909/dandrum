//! Impulse: one unit sample on every channel per incoming event.

use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step,
    offline_only: false,
    bind,
};

/// The root graph renders one channel; a poly voice renders any number.
fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.is_empty() && step.output_buffers.len() == 1 && step.event_inputs.len() == 1
}

fn supports_poly_child_step(step: &RenderStep) -> bool {
    step.input_buffers.is_empty() && !step.output_buffers.is_empty() && step.event_inputs.len() == 1
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(ImpulseStepExecutor)
}

struct ImpulseStepExecutor;

impl PreparedStepExecutor for ImpulseStepExecutor {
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
        arena_processing::process_impulse(&mut process_context, events);
    }
}
