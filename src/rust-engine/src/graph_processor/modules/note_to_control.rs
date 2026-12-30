//! Note to control: the held note as pitch, velocity, slide and gate.

use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::held_notes::HeldNotes;

/// `frequency`, `pitch_ratio`, `velocity` and `slide`.
const CONTROL_OUTPUTS: usize = 4;
/// The `events` input port.
const EVENT_INPUTS: usize = 1;
/// The `gate` event output port.
const EVENT_OUTPUTS: usize = 1;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.is_empty()
        && step.output_buffers.len() == CONTROL_OUTPUTS
        && step.event_inputs.len() == EVENT_INPUTS
        && step.event_outputs.len() == EVENT_OUTPUTS
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(NoteToControlStepExecutor {
        notes: HeldNotes::new(),
    })
}

struct NoteToControlStepExecutor {
    notes: HeldNotes,
}

impl PreparedStepExecutor for NoteToControlStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let (input, output) = context
            .event_queues
            .queue_pair(step.event_inputs[0], step.event_outputs[0])
            .expect("compiled note_to_control queues are distinct and valid");
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_note_to_control_state(
            &mut self.notes,
            &mut process_context,
            input.events(),
            output,
        );
    }

    fn reset_voice(&mut self) {
        self.notes = HeldNotes::new();
    }
}
