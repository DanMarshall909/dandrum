//! Latency compensation: a fixed per-channel delay line inserted by preparation.

use crate::compiled_patch::CompiledConstruction;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == step.output_buffers.len()
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::CompensationDelay { samples } = &context.node.construction else {
        context.construction_mismatch()
    };
    let channels = context.node.widest_output_channel_count();
    Box::new(CompensationDelayStepExecutor {
        samples: (0..channels)
            .map(|_| vec![0.0; *samples].into_boxed_slice())
            .collect(),
        positions: vec![0; channels].into_boxed_slice(),
    })
}

struct CompensationDelayStepExecutor {
    samples: Box<[Box<[f32]>]>,
    positions: Box<[usize]>,
}

impl PreparedStepExecutor for CompensationDelayStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_compensation_delay_states(
            &mut self.samples,
            &mut self.positions,
            &mut process_context,
        );
    }

    fn reset_voice(&mut self) {
        for channel in self.samples.iter_mut() {
            channel.fill(0.0);
        }
        self.positions.fill(0);
    }
}
