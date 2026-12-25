//! Audio output: the stereo sink of legacy test graphs. The legacy renderer
//! reads its input buffers after the block, so the executor does nothing.

use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

/// Left and right.
fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() >= 2
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(AudioOutputStepExecutor)
}

struct AudioOutputStepExecutor;

impl PreparedStepExecutor for AudioOutputStepExecutor {
    fn execute(&mut self, _: &mut PreparedStepContext<'_>, _: &RenderStep) {}
}
