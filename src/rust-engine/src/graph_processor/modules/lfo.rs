//! LFO: a unipolar sine control source.

use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `rate`.
const INPUTS: usize = 1;
const OUTPUTS: usize = 1;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == INPUTS && step.output_buffers.len() == OUTPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(LfoStepExecutor {
        phase: 0.0,
        sample_rate: context.sample_rate,
    })
}

struct LfoStepExecutor {
    phase: f32,
    sample_rate: f32,
}

impl PreparedStepExecutor for LfoStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_lfo_state(
            &mut self.phase,
            self.sample_rate,
            &mut process_context,
        );
    }

    fn reset_voice(&mut self) {
        self.phase = 0.0;
    }
}
