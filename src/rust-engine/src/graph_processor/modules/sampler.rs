//! Sampler: note-triggered playback of one sample with an optional loop.

use crate::compiled_patch::SampleResourceHandle;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `rate`, `start`, `loop_enabled`, `loop_start` and `loop_end`.
const CONTROL_INPUTS: usize = 5;
/// The `trigger` event port.
const EVENT_INPUTS: usize = 1;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == CONTROL_INPUTS
        && !step.output_buffers.is_empty()
        && step.event_inputs.len() == EVENT_INPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let sample = context.node.resources.sample.clone().or_else(|| {
        context
            .sampler_assets
            .get(context.node.id.as_str())
            .cloned()
            .map(SampleResourceHandle::new)
    });
    Box::new(SamplerStepExecutor {
        sample,
        position: 0.0,
        active: false,
    })
}

struct SamplerStepExecutor {
    sample: Option<SampleResourceHandle>,
    position: f32,
    active: bool,
}

impl PreparedStepExecutor for SamplerStepExecutor {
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
        arena_processing::process_sampler_state(
            &self.sample,
            &mut self.position,
            &mut self.active,
            &mut process_context,
            events,
        );
    }

    fn reset_voice(&mut self) {
        self.position = 0.0;
        self.active = false;
    }

    fn is_active(&self) -> bool {
        self.active
    }
}
