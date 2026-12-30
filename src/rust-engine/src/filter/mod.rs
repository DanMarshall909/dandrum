mod adjustment;
mod biquad;
mod comb;
mod diode_ladder;
mod moog;
mod one_pole;
mod oversampled;

pub use adjustment::{CutPlace, FilterAdjustment, SaturatePlace, SaturationShape};
pub use biquad::{BiquadFilter, BiquadMode};
pub use comb::{CombFilter, CombType};
pub use diode_ladder::DiodeLadder;
pub use moog::{AdjustedMoogLadder, MoogLadder};
pub use one_pole::OnePoleFilter;
pub(crate) use oversampled::HalfBand;
pub use oversampled::Oversampled;

/// Frequencies the lowest and highest `cutoff` control values ask for.
pub const MIN_CUTOFF_HZ: f64 = 20.0;
pub const MAX_CUTOFF_HZ: f64 = 20_000.0;

pub trait FilterAlgorithm: Send {
    fn process(&mut self, input: f32) -> f32;
    fn reset(&mut self);
    fn set_cutoff(&mut self, _hz: f64, _sample_rate: f64) {}
    fn set_cutoff_control(&mut self, control: f32, sample_rate: f64) {
        let base: f64 = MAX_CUTOFF_HZ / MIN_CUTOFF_HZ;
        let hz = MIN_CUTOFF_HZ * base.powf(control as f64);
        self.set_cutoff(hz, sample_rate);
    }
    fn set_resonance_control(&mut self, control: f32) {
        self.set_resonance(control as f64);
    }
    fn set_resonance(&mut self, _q: f64) {}
    fn set_gain_db(&mut self, _db: f64) {}
    /// Moves one of the control inputs that the filter's adjustments added,
    /// counted across all of them in the order they are listed.
    fn set_adjustment(&mut self, _input: usize, _value: f32) {}
}

#[cfg(test)]
mod tests;
