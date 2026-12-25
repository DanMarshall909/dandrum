//! Feedback delay: emits stored samples early in the schedule and captures the
//! new ones after it, so a feedback cycle never needs an unevaluated input.

use crate::compiled_patch::CompiledConstruction;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

/// At least one audio channel plus the control path.
const MINIMUM_CHANNELS: usize = 2;

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == step.output_buffers.len()
        && step.output_buffers.len() >= MINIMUM_CHANNELS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::FeedbackDelay { samples } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(FeedbackDelayStepExecutor {
        samples: (0..context.node.total_output_channel_count())
            .map(|_| vec![0.0; *samples].into_boxed_slice())
            .collect(),
        position: 0,
    })
}

struct FeedbackDelayStepExecutor {
    /// One ring per channel over every output port, audio then control.
    samples: Box<[Box<[f32]>]>,
    position: usize,
}

impl PreparedStepExecutor for FeedbackDelayStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::emit_feedback_delay_parts(
            &self.samples,
            self.position,
            &mut process_context,
        );
    }

    fn capture(&mut self, context: &ProcessContext<'_>) {
        arena_processing::capture_feedback_delay_parts(
            &mut self.samples,
            &mut self.position,
            context,
        );
    }

    fn reset_voice(&mut self) {
        for channel in self.samples.iter_mut() {
            channel.fill(0.0);
        }
        self.position = 0;
    }
}
