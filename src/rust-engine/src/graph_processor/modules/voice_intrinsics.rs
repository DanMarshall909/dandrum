//! Voice intrinsics: the note, velocity and gate a compiler-injected source
//! offers a voice. The owning poly region writes them before the voice renders.

use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

/// Note and velocity controls; the gate is an event queue.
fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.is_empty() && step.output_buffers.len() == 2
}

fn bind(_: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(VoiceIntrinsicsStepExecutor)
}

struct VoiceIntrinsicsStepExecutor;

impl PreparedStepExecutor for VoiceIntrinsicsStepExecutor {
    fn execute(&mut self, _: &mut PreparedStepContext<'_>, _: &RenderStep) {}
}
