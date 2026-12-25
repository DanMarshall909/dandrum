//! Note to rate: the last note as a playback rate around middle C.

use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{
    ModuleBindContext, ModuleRuntime, rejected_inside_poly,
};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: rejected_inside_poly,
    offline_only: false,
    bind,
};

/// The rate held until the first note and after a reset.
const UNITY_RATE: f32 = 1.0;

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.is_empty() && step.output_buffers.len() == 1 && step.event_inputs.len() == 1
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(NoteToRateStepExecutor { rate: UNITY_RATE })
}

struct NoteToRateStepExecutor {
    rate: f32,
}

impl PreparedStepExecutor for NoteToRateStepExecutor {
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
        arena_processing::process_note_to_rate_state(&mut self.rate, &mut process_context, events);
    }

    fn reset_voice(&mut self) {
        self.rate = UNITY_RATE;
    }
}
