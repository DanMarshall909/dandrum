//! White noise: one seeded generator per output channel.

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
    step.input_buffers.is_empty() && !step.output_buffers.is_empty()
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Noise { seed } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(NoiseStepExecutor {
        states: (0..context.node.widest_output_channel_count())
            .map(|channel| seed.wrapping_add(channel as u32))
            .collect(),
        initial_seed: *seed,
    })
}

struct NoiseStepExecutor {
    states: Box<[u32]>,
    initial_seed: u32,
}

impl PreparedStepExecutor for NoiseStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_noise_states(&mut self.states, &mut process_context);
    }

    fn reset_voice(&mut self) {
        for (channel, state) in self.states.iter_mut().enumerate() {
            *state = self.initial_seed.wrapping_add(channel as u32);
        }
    }
}
