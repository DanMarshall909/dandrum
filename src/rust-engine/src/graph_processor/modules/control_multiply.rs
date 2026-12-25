//! Control multiply: `value = base * factor` for every sample, stateless.
//! Gain-style destinations combine a base value with a modulator through it.

use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// Buffer positions, in the definition's port order.
const BASE_INPUT: usize = 0;
const FACTOR_INPUT: usize = 1;
const VALUE_OUTPUT: usize = 0;
const INPUTS: usize = 2;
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

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(ControlMultiplyStepExecutor)
}

struct ControlMultiplyStepExecutor;

impl PreparedStepExecutor for ControlMultiplyStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        process_context
            .write_output_from_two_inputs(VALUE_OUTPUT, BASE_INPUT, FACTOR_INPUT, |base, factor| {
                base * factor
            })
            .expect("control multiply buffers are present in a supported arena step");
    }
}
