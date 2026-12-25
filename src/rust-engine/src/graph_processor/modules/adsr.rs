//! ADSR: a gated attack, decay, sustain and release envelope.

use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `attack`, `decay`, `sustain` and `release`.
const CONTROL_INPUTS: usize = 4;
/// The `value` envelope.
const OUTPUTS: usize = 1;
/// The `gate` event port.
const EVENT_INPUTS: usize = 1;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == CONTROL_INPUTS
        && step.output_buffers.len() == OUTPUTS
        && step.event_inputs.len() == EVENT_INPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(AdsrStepExecutor {
        level: 0.0,
        gate_active: false,
        release_start_frame: 0,
        release_start_level: 0.0,
        sample_rate: context.sample_rate,
    })
}

struct AdsrStepExecutor {
    level: f32,
    gate_active: bool,
    release_start_frame: u64,
    release_start_level: f32,
    sample_rate: f32,
}

impl PreparedStepExecutor for AdsrStepExecutor {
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
        arena_processing::process_adsr_state(
            &mut self.level,
            &mut self.gate_active,
            &mut self.release_start_frame,
            &mut self.release_start_level,
            self.sample_rate,
            &mut process_context,
            events,
            context.block_start_frame,
        );
    }

    fn reset_voice(&mut self) {
        self.level = 0.0;
        self.gate_active = false;
        self.release_start_frame = 0;
        self.release_start_level = 0.0;
    }

    fn is_active(&self) -> bool {
        self.gate_active || self.level > 0.001
    }
}
