//! Spectral processor: windowed overlap-add resynthesis with a spectral gate.
//!
//! The compiled construction plans the transforms, because this file is part
//! of the realtime path and must not size or plan them itself.

use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::spectral::SpectralProcessor;

/// Mono `audio_in` plus the `threshold` and `mix` controls.
const INPUTS: usize = 3;
/// Mono `audio_out`.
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
    let Some(processor) = context.node.construction.prepare_spectral_processor() else {
        context.construction_mismatch()
    };
    Box::new(SpectralStepExecutor { processor })
}

struct SpectralStepExecutor {
    processor: SpectralProcessor,
}

impl PreparedStepExecutor for SpectralStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_spectral_processor_state(
            &mut self.processor,
            &mut process_context,
        );
    }

    fn reset_voice(&mut self) {
        self.processor.reset();
    }
}
