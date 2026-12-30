//! Accent sweep: an accent through a capacitor that keeps some of its charge.

use crate::accent_sweep::AccentSweep;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::kernel::builtins::ACCENT_SWEEP_THRESHOLD_DEFAULT;

const VALUE_INPUT: usize = 0;
const RESONANCE_INPUT: usize = 1;
const THRESHOLD_INPUT: usize = 2;
const INPUTS: usize = 3;
const VALUE_OUTPUT: usize = 0;
const OUTPUTS: usize = 1;
const MS_PER_SECOND: f32 = 1000.0;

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
    Box::new(AccentSweepStepExecutor {
        sweep: AccentSweep::default(),
        step_ms: MS_PER_SECOND / context.sample_rate,
    })
}

struct AccentSweepStepExecutor {
    sweep: AccentSweep,
    step_ms: f32,
}

impl PreparedStepExecutor for AccentSweepStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        for frame in 0..process_context.frames() {
            let value = process_context.input_sample(VALUE_INPUT, frame, 0.0);
            let resonance = process_context.input_sample(RESONANCE_INPUT, frame, 0.0);
            let threshold = process_context.input_sample(
                THRESHOLD_INPUT,
                frame,
                ACCENT_SWEEP_THRESHOLD_DEFAULT as f32,
            );
            let output = self
                .sweep
                .next(value, resonance.clamp(0.0, 1.0), threshold, self.step_ms);
            process_context
                .set_output_sample(VALUE_OUTPUT, frame, output)
                .expect("accent sweep output is present in a supported arena step");
        }
    }

    fn reset_voice(&mut self) {
        self.sweep.reset();
    }
}
