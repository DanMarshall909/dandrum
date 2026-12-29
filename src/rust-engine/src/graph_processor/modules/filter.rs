//! Filter: one selectable filter algorithm per audio channel.

use crate::compiled_patch::{CompiledConstruction, CompiledFilterAlgorithm};
use crate::filter::{BiquadFilter, BiquadMode, CombFilter, FilterAlgorithm, MoogLadder};
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `cutoff`, `resonance`, `gain`, `bass_compensation` and `drive`, after the
/// audio channels.
const CONTROL_INPUTS: usize = 5;
/// Biquad corner and Q before the first control sample retunes it.
pub(in crate::graph_processor) const INITIAL_BIQUAD_HZ: f64 = 1000.0;
pub(in crate::graph_processor) const INITIAL_BIQUAD_Q: f64 = 0.707;
pub(in crate::graph_processor) const INITIAL_PEAKING_GAIN_DB: f64 = 0.0;
/// Comb pitch and feedback before the first control sample retunes it.
pub(in crate::graph_processor) const INITIAL_COMB_HZ: f64 = 440.0;
pub(in crate::graph_processor) const INITIAL_COMB_GAIN: f64 = 0.5;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == step.output_buffers.len() + CONTROL_INPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Filter { algorithm } = &context.node.construction else {
        context.construction_mismatch()
    };
    let sample_rate = context.sample_rate as f64;
    let make_filter = || -> Box<dyn FilterAlgorithm> {
        match algorithm {
            CompiledFilterAlgorithm::Moog => Box::new(MoogLadder::new(sample_rate)),
            CompiledFilterAlgorithm::Biquad(mode) => {
                let norm = INITIAL_BIQUAD_HZ / sample_rate;
                match mode {
                    BiquadMode::Peaking => Box::new(BiquadFilter::new_peaking(
                        norm,
                        INITIAL_BIQUAD_Q,
                        INITIAL_PEAKING_GAIN_DB,
                    )),
                    BiquadMode::Highpass => {
                        Box::new(BiquadFilter::new_highpass(norm, INITIAL_BIQUAD_Q))
                    }
                    BiquadMode::Lowpass => {
                        Box::new(BiquadFilter::new_lowpass(norm, INITIAL_BIQUAD_Q))
                    }
                }
            }
            CompiledFilterAlgorithm::Comb(comb_type) => Box::new(CombFilter::new(
                sample_rate,
                sample_rate / INITIAL_COMB_HZ,
                INITIAL_COMB_GAIN,
                *comb_type,
            )),
        }
    };
    Box::new(FilterStepExecutor {
        filters: (0..context.node.widest_output_channel_count())
            .map(|_| make_filter())
            .collect(),
        sample_rate,
    })
}

struct FilterStepExecutor {
    filters: Box<[Box<dyn crate::filter::FilterAlgorithm>]>,
    sample_rate: f64,
}

impl PreparedStepExecutor for FilterStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_filter_states(
            &mut self.filters,
            self.sample_rate,
            &mut process_context,
        );
    }

    fn reset_voice(&mut self) {
        for filter in self.filters.iter_mut() {
            filter.reset();
        }
    }
}
