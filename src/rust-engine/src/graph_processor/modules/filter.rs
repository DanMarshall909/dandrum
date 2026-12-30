//! Filter: one selectable filter algorithm per audio channel.

use crate::compiled_patch::{CompiledConstruction, CompiledFilterAlgorithm};
use crate::filter::{
    AdjustedMoogLadder, BiquadFilter, BiquadMode, CombFilter, DiodeLadder, FilterAdjustment,
    FilterAlgorithm, MoogLadder, Oversampled,
};
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `cutoff`, `resonance` and `gain`, after the audio channels.
pub(in crate::graph_processor) const CONTROL_INPUTS: usize = 3;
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
    // Adjustments add control inputs after these.
    step.input_buffers.len() >= step.output_buffers.len() + CONTROL_INPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::Filter {
        algorithm,
        adjustments,
        oversampled,
    } = &context.node.construction
    else {
        context.construction_mismatch()
    };
    let sample_rate = context.sample_rate as f64;
    let ladder_rate = if *oversampled {
        sample_rate * f64::from(Oversampled::<MoogLadder>::FACTOR)
    } else {
        sample_rate
    };
    let make_filter = || -> Box<dyn FilterAlgorithm> {
        match algorithm {
            CompiledFilterAlgorithm::Moog => match (adjustments.is_empty(), oversampled) {
                (true, false) => Box::new(MoogLadder::new(ladder_rate)),
                (true, true) => Box::new(Oversampled::new(MoogLadder::new(ladder_rate))),
                (false, false) => Box::new(AdjustedMoogLadder::new(ladder_rate, adjustments)),
                (false, true) => Box::new(Oversampled::new(AdjustedMoogLadder::new(
                    ladder_rate,
                    adjustments,
                ))),
            },
            CompiledFilterAlgorithm::DiodeLadder if *oversampled => {
                Box::new(Oversampled::new(DiodeLadder::new(ladder_rate)))
            }
            CompiledFilterAlgorithm::DiodeLadder => Box::new(DiodeLadder::new(ladder_rate)),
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
        adjustment_defaults: adjustments
            .iter()
            .flat_map(FilterAdjustment::inputs)
            .map(|(_, control)| control.default() as f32)
            .collect(),
        sample_rate,
    })
}

struct FilterStepExecutor {
    filters: Box<[Box<dyn crate::filter::FilterAlgorithm>]>,
    /// The default of each control input that the adjustments added.
    adjustment_defaults: Box<[f32]>,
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
            &self.adjustment_defaults,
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
