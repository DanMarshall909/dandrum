//! Reverb: a mono or stereo diffuse tail.

use crate::compiled_patch::CompiledConstruction;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::reverb::Reverb;

/// The controls that follow the audio channels.
const CONTROL_INPUTS: usize = 8;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    matches!(step.output_buffers.len(), 1 | 2)
        && step.input_buffers.len() == step.output_buffers.len() + CONTROL_INPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Reverb { interpolation } = &context.node.construction else {
        context.construction_mismatch()
    };
    let mut processor = Reverb::new(context.sample_rate as f64);
    processor.set_interpolation(*interpolation);
    Box::new(ReverbStepExecutor { processor })
}

struct ReverbStepExecutor {
    processor: crate::reverb::Reverb,
}

impl PreparedStepExecutor for ReverbStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_reverb_state(&mut self.processor, &mut process_context);
    }

    fn reset_voice(&mut self) {
        self.processor.reset();
    }
}
