//! Drift: a slow random control source.

use crate::compiled_patch::CompiledConstruction;
use crate::drift::Drift;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::kernel::builtins::{DRIFT_RATE_DEFAULT_HZ, DRIFT_VARIANT_DEFAULT};

const RATE_INPUT: usize = 0;
const VARIANT_INPUT: usize = 1;
const INPUTS: usize = 2;
const VALUE_OUTPUT: usize = 0;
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
    let CompiledConstruction::Drift { seed } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(DriftStepExecutor {
        drift: Drift::new(*seed),
        sample_rate: context.sample_rate,
    })
}

struct DriftStepExecutor {
    drift: Drift,
    sample_rate: f32,
}

impl PreparedStepExecutor for DriftStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        for frame in 0..process_context.frames() {
            let rate =
                process_context.input_sample(RATE_INPUT, frame, DRIFT_RATE_DEFAULT_HZ as f32);
            let variant =
                process_context.input_sample(VARIANT_INPUT, frame, DRIFT_VARIANT_DEFAULT as f32);
            // The conversion takes anything below 0, and a NaN, as 0.
            let value = self
                .drift
                .next(variant.round() as u32, rate / self.sample_rate);
            process_context
                .set_output_sample(VALUE_OUTPUT, frame, value)
                .expect("drift output is present in a supported arena step");
        }
    }

    fn reset_voice(&mut self) {
        self.drift.reset();
    }
}
