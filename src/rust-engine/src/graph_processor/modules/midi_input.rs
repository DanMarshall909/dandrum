//! MIDI input: the host writes its events into this step's queue before rendering.

use crate::graph_processor::module_runtime::{
    ModuleBindContext, ModuleRuntime, rejected_inside_poly,
};
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: rejected_inside_poly,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.is_empty() && step.output_buffers.is_empty() && step.event_outputs.len() == 1
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(MidiInputStepExecutor)
}

struct MidiInputStepExecutor;

impl PreparedStepExecutor for MidiInputStepExecutor {
    fn execute(&mut self, _: &mut PreparedStepContext<'_>, _: &RenderStep) {}
}
