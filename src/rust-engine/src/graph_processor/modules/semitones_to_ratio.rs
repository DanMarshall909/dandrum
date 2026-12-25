//! Semitones to ratio: `ratio = 2^(semitones / 12)` for every sample, stateless.
//! Pitch offsets are summed in semitones and converted once, here.

use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// Equal temperament: an octave doubles the frequency.
const SEMITONES_PER_OCTAVE: f32 = 12.0;
const OCTAVE_RATIO: f32 = 2.0;
/// Buffer positions of the only input and output.
const SEMITONES_INPUT: usize = 0;
const RATIO_OUTPUT: usize = 0;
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

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(SemitonesToRatioStepExecutor)
}

struct SemitonesToRatioStepExecutor;

impl PreparedStepExecutor for SemitonesToRatioStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        process_context
            .write_output_from_input(RATIO_OUTPUT, SEMITONES_INPUT, |semitones| {
                OCTAVE_RATIO.powf(semitones / SEMITONES_PER_OCTAVE)
            })
            .expect("semitones to ratio buffers are present in a supported arena step");
    }
}
