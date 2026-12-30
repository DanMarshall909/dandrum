//! Oscillator: a waveform that starts each note at its `phase` input, or runs
//! free across notes.

use crate::compiled_patch::CompiledConstruction;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;
use crate::kernel::builtins::OSCILLATOR_PHASE_DEFAULT;
use crate::oscillator::circuit::CircuitOscillator;
use crate::oscillator::{OSCILLATOR_BASE_HZ, PhaseMode};

/// `pitch` and `phase`.
const INPUTS: usize = 2;
const PITCH_INPUT: usize = 0;
const PHASE_INPUT: usize = 1;
const PITCH_DEFAULT: f32 = 1.0;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() <= INPUTS && !step.output_buffers.is_empty()
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Oscillator {
        waveform,
        phase_mode,
    } = &context.node.construction
    else {
        context.construction_mismatch()
    };
    Box::new(OscillatorStepExecutor {
        phase: None,
        sample_rate: context.sample_rate,
        waveform: *waveform,
        circuit: waveform
            .circuit()
            .map(|wave| CircuitOscillator::new(wave, context.sample_rate)),
        phase_mode: *phase_mode,
    })
}

struct OscillatorStepExecutor {
    /// `None` until the next frame reads the `phase` input.
    phase: Option<f32>,
    sample_rate: f32,
    waveform: crate::oscillator::Waveform,
    /// Makes the waveforms that depend on more than the phase.
    circuit: Option<CircuitOscillator>,
    phase_mode: PhaseMode,
}

impl OscillatorStepExecutor {
    fn restart(&mut self) {
        self.phase = None;
        if let Some(circuit) = &mut self.circuit {
            circuit.reset();
        }
    }
}

impl PreparedStepExecutor for OscillatorStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        let phase = self.phase.get_or_insert_with(|| {
            process_context
                .input_sample(PHASE_INPUT, 0, OSCILLATOR_PHASE_DEFAULT as f32)
                .rem_euclid(1.0)
        });
        let Some(circuit) = &mut self.circuit else {
            arena_processing::process_oscillator_state(
                phase,
                self.sample_rate,
                self.waveform,
                &mut process_context,
            );
            return;
        };
        for frame in 0..process_context.frames() {
            let pitch = process_context.input_sample(PITCH_INPUT, frame, PITCH_DEFAULT);
            let sample = circuit.next(phase, OSCILLATOR_BASE_HZ * pitch);
            for channel in 0..process_context.output_count() {
                process_context
                    .set_output_sample(channel, frame, sample)
                    .expect("oscillator output buffers are present in a supported arena step");
            }
        }
    }

    fn reset_voice(&mut self) {
        if self.phase_mode == PhaseMode::Retrigger {
            self.restart();
        }
    }

    fn reset_all(&mut self) {
        self.restart();
    }
}
