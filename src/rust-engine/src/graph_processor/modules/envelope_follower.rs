//! Envelope follower: turns an audio level into a control signal.

use crate::compiled_patch::CompiledConstruction;
use crate::envelope_follower::EnvelopeFollower;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `audio_in`, `attack`, `release`, `amount`, `offset` and `invert`.
const INPUTS: usize = 6;
const OUTPUTS: usize = 1;
/// Time constants before the first control sample replaces them.
pub(in crate::graph_processor) const INITIAL_ATTACK_MS: f64 = 5.0;
pub(in crate::graph_processor) const INITIAL_RELEASE_MS: f64 = 50.0;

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
    let CompiledConstruction::EnvelopeFollower { mode } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(EnvelopeFollowerStepExecutor {
        detector: EnvelopeFollower::new(
            context.sample_rate as f64,
            INITIAL_ATTACK_MS,
            INITIAL_RELEASE_MS,
            *mode,
        ),
        mode: *mode,
    })
}

struct EnvelopeFollowerStepExecutor {
    detector: crate::envelope_follower::EnvelopeFollower,
    mode: crate::envelope_follower::DetectionMode,
}

impl PreparedStepExecutor for EnvelopeFollowerStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_envelope_follower_state(
            &mut self.detector,
            self.mode,
            &mut process_context,
        );
    }

    fn reset_voice(&mut self) {
        self.detector.reset();
    }
}
