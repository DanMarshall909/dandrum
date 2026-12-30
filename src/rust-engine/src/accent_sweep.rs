//! The accent sweep of the TB-303, after its service schematic and, for the
//! value of the knob, Robin Whittle's description of the circuit
//! (firstpr.com.au/rwi/dfish/303-unique.html). An accent
//! charges a capacitor through a diode, and the second half of the resonance
//! knob sets how much of the output comes from that charge. At low resonance
//! the output follows the accent at once. At high resonance it swells and
//! lags, and it climbs over accents that follow each other closely, because
//! the charge has no time to leave.

/// In kilohms. With `CHARGE_MICROFARADS` they give times in milliseconds.
const DIODE_KILOHMS: f32 = 47.0;
const KNOB_KILOHMS: f32 = 100.0;
const OUTPUT_KILOHMS: f32 = 100.0;
const CHARGE_MICROFARADS: f32 = 1.0;
/// Far below hearing. Ends a fading charge before its numbers get slow.
const EMPTY: f32 = 1e-20;

#[derive(Clone, Copy, Debug, Default)]
pub struct AccentSweep {
    charge: f32,
}

impl AccentSweep {
    /// The output for `input`, an envelope that is 0 without an accent. The
    /// diode takes `threshold` off it. `resonance` runs from 0 to 1.
    pub fn next(&mut self, input: f32, resonance: f32, threshold: f32, step_ms: f32) -> f32 {
        let to_charge = KNOB_KILOHMS * (1.0 - resonance);
        let to_diode = DIODE_KILOHMS + KNOB_KILOHMS * resonance;
        // The diode conducts while the input is above what the charge alone
        // leaves at the output.
        let resting = self.charge * OUTPUT_KILOHMS / (OUTPUT_KILOHMS + to_charge);
        let driven = input - threshold;
        let (target, source) = if driven > resting {
            let parallel = OUTPUT_KILOHMS * to_diode / (OUTPUT_KILOHMS + to_diode);
            (
                driven * OUTPUT_KILOHMS / (OUTPUT_KILOHMS + to_diode),
                parallel,
            )
        } else {
            (0.0, OUTPUT_KILOHMS)
        };
        let resistance = to_charge + source;
        let output = self.charge + (target - self.charge) * to_charge / resistance;
        let passed = 1.0 - (-step_ms / (resistance * CHARGE_MICROFARADS)).exp();
        self.charge += (target - self.charge) * passed;
        if self.charge < EMPTY {
            self.charge = 0.0;
        }
        output
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: f32 = 0.1;
    /// The decay of an accented note.
    const DECAY_MS: f32 = 75.0;

    /// The highest output during each of `count` accents, `spacing_ms` apart.
    fn peaks(resonance: f32, spacing_ms: usize, count: usize) -> Vec<f32> {
        let mut sweep = AccentSweep::default();
        (0..count)
            .map(|_| {
                (0..spacing_ms)
                    .map(|ms| {
                        let accent = (-(ms as f32) / DECAY_MS).exp();
                        sweep.next(accent, resonance, THRESHOLD, 1.0)
                    })
                    .fold(0.0, f32::max)
            })
            .collect()
    }

    #[test]
    fn accents_close_together_climb_at_high_resonance() {
        let close = peaks(1.0, 125, 4);
        assert!(
            close.windows(2).all(|pair| pair[1] > pair[0]) && close[3] > 1.2 * close[0],
            "each sixteenth at 120 bpm should start from the charge before it, but peaks are {close:?}"
        );
        let apart = peaks(1.0, 3000, 2);
        assert!(
            (apart[1] / apart[0] - 1.0).abs() < 1e-3,
            "after 3 s the charge should be gone, but peaks are {apart:?}"
        );
    }

    #[test]
    fn resonance_turns_a_sharp_accent_into_a_swell() {
        let start = |resonance| AccentSweep::default().next(1.0, resonance, THRESHOLD, 1.0);
        // An empty charge is a short to ground: 50k below the diode's 47k,
        // which leaves 0.9 * 50 / 97.
        let sharp = start(0.0);
        assert!(
            (sharp - 0.463_9).abs() < 1e-3,
            "at no resonance the accent should be there at once, but starts at {sharp}"
        );
        assert_eq!(
            start(1.0),
            0.0,
            "at full resonance it should start from nothing"
        );
        assert!(
            peaks(1.0, 500, 1)[0] < sharp,
            "the swell should be lower than the sharp accent"
        );
    }

    #[test]
    fn an_accent_below_the_diode_does_nothing_and_reset_empties_the_charge() {
        let mut sweep = AccentSweep::default();
        assert_eq!(
            sweep.next(THRESHOLD, 0.5, THRESHOLD, 1.0),
            0.0,
            "the diode should block what is not above its threshold"
        );
        for _ in 0..100 {
            sweep.next(1.0, 0.5, THRESHOLD, 1.0);
        }
        assert!(
            sweep.next(0.0, 0.5, THRESHOLD, 1.0) > 0.1,
            "the charge should outlast its accent"
        );
        for _ in 0..10_000 {
            sweep.next(0.0, 0.5, THRESHOLD, 1.0);
        }
        assert_eq!(
            sweep.charge, 0.0,
            "an old charge should end, not fade forever"
        );
        sweep.next(1.0, 0.5, THRESHOLD, 1.0);
        sweep.reset();
        assert_eq!(
            sweep.next(0.0, 0.5, THRESHOLD, 1.0),
            0.0,
            "reset should empty the charge"
        );
    }
}
