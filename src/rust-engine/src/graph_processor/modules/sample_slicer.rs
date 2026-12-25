//! Sample slicer: plays the slice selected when a note arrives.

use crate::compiled_patch::{CompiledConstruction, SampleResourceHandle};
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::kernel::document::SampleSlice;

/// `slice_index`, `pitch_ratio` and `level`.
const CONTROL_INPUTS: usize = 3;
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
    let CompiledConstruction::SampleSlicer {
        slices,
        playback_rate_scale,
    } = &context.node.construction
    else {
        context.construction_mismatch()
    };
    Box::new(SampleSlicerStepExecutor {
        sample: context.node.resources.sample.clone(),
        slices: slices.clone(),
        playback_rate_scale: *playback_rate_scale,
        selected_slice: 0,
        position: 0.0,
        active: false,
    })
}

struct SampleSlicerStepExecutor {
    sample: Option<SampleResourceHandle>,
    slices: Box<[SampleSlice]>,
    playback_rate_scale: f64,
    selected_slice: usize,
    position: f64,
    active: bool,
}

impl PreparedStepExecutor for SampleSlicerStepExecutor {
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
        arena_processing::process_sample_slicer_state(
            &self.sample,
            &self.slices,
            self.playback_rate_scale,
            &mut self.selected_slice,
            &mut self.position,
            &mut self.active,
            &mut process_context,
            events,
        );
    }

    fn reset_voice(&mut self) {
        self.selected_slice = 0;
        self.position = 0.0;
        self.active = false;
    }

    fn is_active(&self) -> bool {
        self.active
    }
}
