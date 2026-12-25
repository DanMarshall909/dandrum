//! Curve mapper: shapes a control signal through a static transfer curve.

use crate::compiled_patch::CompiledConstruction;
use crate::curve_mapper::CurveMapper;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `value`, `amount`, `bias`, `scale` and `offset`.
const INPUTS: usize = 5;
const OUTPUTS: usize = 1;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == INPUTS && step.output_buffers.len() == OUTPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::CurveMapper { curve, steps } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(CurveMapperStepExecutor {
        mapper: CurveMapper::new(*curve, *steps),
    })
}

struct CurveMapperStepExecutor {
    mapper: CurveMapper,
}

impl PreparedStepExecutor for CurveMapperStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_curve_mapper_state(&mut self.mapper, &mut process_context);
    }
}
