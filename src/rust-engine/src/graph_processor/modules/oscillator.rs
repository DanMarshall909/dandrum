//! Oscillator: a free-running waveform whose phase survives voice reuse.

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
    step.input_buffers.len() <= 1 && !step.output_buffers.is_empty()
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Oscillator { waveform } = &context.node.construction else {
        context.construction_mismatch()
    };
    Box::new(OscillatorStepExecutor {
        phase: 0.0,
        sample_rate: context.sample_rate,
        waveform: *waveform,
    })
}

struct OscillatorStepExecutor {
    phase: f32,
    sample_rate: f32,
    waveform: crate::oscillator::Waveform,
}

impl PreparedStepExecutor for OscillatorStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_oscillator_state(
            &mut self.phase,
            self.sample_rate,
            self.waveform,
            &mut process_context,
        );
    }

    fn reset_all(&mut self) {
        self.phase = 0.0;
    }
}
