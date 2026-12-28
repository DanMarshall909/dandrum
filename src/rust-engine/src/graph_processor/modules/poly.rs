//! Poly: hands its inputs to the prepared region that owns the voices.
//!
//! The region (`polyphony.rs`) holds every voice's state and its child
//! executors, and the processor resets it directly, so this executor has none.

use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_every_shape,
    supports_poly_child_step: supports_every_shape,
    offline_only: false,
    bind,
};

/// The wrapped definition declares the ports, and preparation checks its child
/// modules separately.
fn supports_every_shape(_: &RenderStep) -> bool {
    true
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(PolyStepExecutor)
}

struct PolyStepExecutor;

impl PreparedStepExecutor for PolyStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        execute_poly_step(context, step);
    }
}

pub(in crate::graph_processor) fn execute_poly_step(
    context: &mut PreparedStepContext<'_>,
    step: &RenderStep,
) {
    let events = step
        .event_inputs
        .first()
        .and_then(|queue| context.event_queues.queue_ref(queue.0))
        .map_or(&[][..], |queue| queue.events());
    let region = context
        .poly_regions
        .get_mut(
            step.poly_region_index
                .expect("poly step has a region index"),
        )
        .expect("prepared poly region exists");
    // A note resets its voice and sets its controls for everything rendered
    // after it, so render up to each note before applying it.
    let mut start = 0;
    while start < context.frames {
        let end = events
            .iter()
            .map(|event| event.frame_offset as usize)
            .filter(|&offset| offset > start)
            .min()
            .unwrap_or(context.frames)
            .min(context.frames);
        let frames = start..end;
        if start > 0 {
            region.begin_block(frames.len(), context.block_start_frame + start as u64);
        }
        region.route_note_events(events, &frames);
        region.render_into(
            context.arena,
            &step.input_buffers,
            &step.event_inputs,
            context.event_queues,
            &step.output_buffers,
            frames,
        );
        start = end;
    }
}
