//! Retired delay kinds: named by old patches, rendered by nothing.
//!
//! Compilation rejects them before a step exists, so binding one is a bug.

use crate::graph_processor::module_runtime::{
    ModuleBindContext, ModuleRuntime, rejected_inside_poly,
};
use crate::graph_processor::realtime_graph_processor::PreparedStepExecutor;
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: rejected_in_root,
    supports_poly_child_step: rejected_inside_poly,
    offline_only: false,
    bind,
};

fn rejected_in_root(_: &RenderStep) -> bool {
    false
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    panic!(
        "{} module {} has no renderer",
        context.node.module_type,
        context.node.id.as_str()
    )
}
