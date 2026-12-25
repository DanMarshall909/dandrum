//! Event filter: forwards only the events for its selected note.

use crate::compiled_patch::CompiledConstruction;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::CompiledEventEdge;
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.is_empty()
        && step.output_buffers.is_empty()
        && step.event_inputs.len() == 1
        && step.event_outputs.len() == 1
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::EventFilter { note } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(EventFilterStepExecutor { note: *note })
}

struct EventFilterStepExecutor {
    note: Option<u8>,
}

impl PreparedStepExecutor for EventFilterStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let edge = CompiledEventEdge {
            source: step.event_inputs[0],
            destination: step.event_outputs[0],
        };
        let _ = context
            .event_queues
            .route_filtered_event_edge(edge, self.note);
    }
}
