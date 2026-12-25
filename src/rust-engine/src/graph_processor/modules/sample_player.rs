//! Sample player: a prepared region, one-shot, gated or looped.

use crate::compiled_patch::{CompiledConstruction, SampleInterpolation, SampleResourceHandle};
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::kernel::document::SampleRegion;

/// `pitch_ratio`, `start_offset`, `level` and `pan`.
const CONTROL_INPUTS: usize = 4;
/// The `trigger` and `gate` event ports.
const EVENT_INPUTS: usize = 2;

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
    let CompiledConstruction::SamplePlayer {
        region,
        mode,
        interpolation,
        playback_rate_scale,
    } = &context.node.construction
    else {
        context.construction_mismatch()
    };
    Box::new(SamplePlayerStepExecutor {
        sample: context.node.resources.sample.clone(),
        region: region.clone(),
        mode: mode.clone(),
        interpolation: *interpolation,
        playback_rate_scale: *playback_rate_scale,
        position: 0.0,
        active: false,
    })
}

struct SamplePlayerStepExecutor {
    sample: Option<SampleResourceHandle>,
    region: SampleRegion,
    mode: String,
    interpolation: SampleInterpolation,
    playback_rate_scale: f64,
    position: f64,
    active: bool,
}

impl PreparedStepExecutor for SamplePlayerStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let events = context
            .event_queues
            .queue_ref(step.event_inputs[0].0)
            .map_or(&[][..], |queue| queue.events());
        let gate_events = context
            .event_queues
            .queue_ref(step.event_inputs[1].0)
            .map_or(&[][..], |queue| queue.events());
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_sample_player_state(
            &self.sample,
            &self.region,
            &self.mode,
            self.interpolation,
            self.playback_rate_scale,
            &mut self.position,
            &mut self.active,
            &mut process_context,
            events,
            gate_events,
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
