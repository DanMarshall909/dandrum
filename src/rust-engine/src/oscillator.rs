use std::f32::consts::TAU;

use crate::builtins::{
    PHASE_MODE_FREE, PHASE_MODE_RETRIGGER, WAVEFORM_CLEAN_SAW, WAVEFORM_SAW, WAVEFORM_SINE,
    WAVEFORM_SQUARE, WAVEFORM_TRANSISTOR_SQUARE, WAVEFORM_TRIANGLE,
};

pub mod circuit;

use circuit::CircuitWave;

/// Reference frequency (Hz) produced by the oscillator when its `pitch` input
/// carries a ratio of `1.0`. A drum body oscillator tunes itself by driving this
/// input with `target_hz / OSCILLATOR_BASE_HZ`.
pub const OSCILLATOR_BASE_HZ: f32 = 220.0;

/// Selectable oscillator waveform shapes.
///
/// `Saw` preserves the historical rising-ramp behaviour and remains the default
/// so existing patches render identically when no `waveform` parameter is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform {
    Saw,
    Sine,
    Triangle,
    Square,
    /// A saw with its jump rounded off, so that few harmonics fold back down.
    CleanSaw,
    /// The square of a TB-303, which changes with the pitch.
    TransistorSquare,
}

impl Waveform {
    pub const DEFAULT: Self = Self::Saw;

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            WAVEFORM_SAW => Some(Self::Saw),
            WAVEFORM_SINE => Some(Self::Sine),
            WAVEFORM_TRIANGLE => Some(Self::Triangle),
            WAVEFORM_SQUARE => Some(Self::Square),
            WAVEFORM_CLEAN_SAW => Some(Self::CleanSaw),
            WAVEFORM_TRANSISTOR_SQUARE => Some(Self::TransistorSquare),
            _ => None,
        }
    }

    /// The circuit that makes this waveform, if [`Self::sample`] cannot.
    pub fn circuit(self) -> Option<CircuitWave> {
        match self {
            Self::CleanSaw => Some(CircuitWave::Saw),
            Self::TransistorSquare => Some(CircuitWave::Square),
            Self::Saw | Self::Sine | Self::Triangle | Self::Square => None,
        }
    }

    /// Evaluate the waveform at a normalised phase in `[0.0, 1.0)`, returning a
    /// sample in `[-1.0, 1.0]`. A waveform with a [`Self::circuit`] gives its
    /// plain counterpart.
    pub fn sample(self, phase: f32) -> f32 {
        match self {
            Self::Saw | Self::CleanSaw => phase * 2.0 - 1.0,
            Self::Sine => (phase * TAU).sin(),
            Self::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
            Self::Square | Self::TransistorSquare => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }
}

/// What a new note does to an oscillator's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseMode {
    /// Start it at the `phase` input.
    Retrigger,
    /// Leave it running from the voice's previous note.
    Free,
}

impl PhaseMode {
    pub const DEFAULT: Self = Self::Retrigger;

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            PHASE_MODE_RETRIGGER => Some(Self::Retrigger),
            PHASE_MODE_FREE => Some(Self::Free),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_waveform_name_is_rejected() {
        assert!(
            Waveform::from_str("noise").is_none(),
            "only declared oscillator waveforms should parse"
        );
    }

    #[test]
    fn phase_mode_names_parse_and_others_are_rejected() {
        assert_eq!(
            [PHASE_MODE_RETRIGGER, PHASE_MODE_FREE, "sync"].map(PhaseMode::from_str),
            [Some(PhaseMode::Retrigger), Some(PhaseMode::Free), None],
            "only declared phase modes should parse"
        );
    }

    #[test]
    fn saw_is_the_default_and_preserves_rising_ramp_behaviour() {
        assert_eq!(
            Waveform::DEFAULT,
            Waveform::Saw,
            "saw must remain the default so existing patches are unchanged"
        );
        assert_approx_eq!(
            Waveform::Saw.sample(0.0),
            -1.0,
            1e-6,
            "saw should start at -1.0"
        );
        assert_approx_eq!(
            Waveform::Saw.sample(0.5),
            0.0,
            1e-6,
            "saw should cross zero at half phase"
        );
    }

    #[test]
    fn sine_crosses_zero_at_phase_boundaries_and_peaks_at_quarter() {
        assert_approx_eq!(
            Waveform::Sine.sample(0.0),
            0.0,
            1e-6,
            "sine should be zero at phase 0"
        );
        assert_approx_eq!(
            Waveform::Sine.sample(0.25),
            1.0,
            1e-6,
            "sine should peak at quarter phase"
        );
    }

    #[test]
    fn triangle_and_square_stay_within_unit_range() {
        for step in 0..=100 {
            let phase = step as f32 / 100.0;
            for waveform in [Waveform::Triangle, Waveform::Square] {
                let sample = waveform.sample(phase);
                assert!(
                    (-1.0..=1.0).contains(&sample),
                    "waveform {waveform:?} should stay within [-1, 1] at phase {phase}"
                );
            }
        }
    }
}
