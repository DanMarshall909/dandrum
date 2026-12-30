//! The diode ladder of the TB-303 and its relatives.

use super::FilterAlgorithm;

const STAGES: usize = 4;
/// The feedback from which the ladder sustains its own oscillation. It is where
/// `s^4 + 7s^3 + 15s^2 + 10s + 1 + feedback` reaches zero for a steady sine. That leaves out the low cut in the loop,
/// which asks for more at low cutoffs.
const OSCILLATION_FEEDBACK: f64 = 15.0 * 10.0 / 7.0 - 100.0 / 49.0 - 1.0;
/// Full resonance goes a little past that, as the Moog ladder's does.
const MAX_FEEDBACK: f64 = 1.05 * OSCILLATION_FEEDBACK;
/// The square of the frequency of that oscillation, as a multiple of the rate
/// at which one stage alone would respond.
const OSCILLATION_RATE_SQUARED: f64 = 10.0 / 7.0;
/// The coupling capacitors in the loop, as one low cut. It is a fit to 100
/// recorded notes; the capacitors' own corners add up to 34 Hz.
const LOOP_LOW_CUT_HZ: f64 = 43.0;
/// The original also sends its feedback on to its amplifier, which gives back
/// some of the level that feedback takes. Fitted to the same notes. The
/// resistors of the service schematic give 0.175.
const MAKEUP_PER_FEEDBACK: f64 = 0.165;
/// The highest cutoff, as a part of the sample rate.
const MAX_NORMALIZED_CUTOFF: f64 = 0.49;
/// Far below hearing. Ends a fading tail before its numbers get slow.
const SILENCE: f64 = 1e-30;
const SOLVER_TOLERANCE: f64 = 1e-9;
/// Bounds the work of a sample; ordinary levels need two or three steps.
const SOLVER_STEPS: usize = 12;

/// A low-pass of four stages that load each other, as nothing isolates the
/// diodes and capacitors of the circuit. It starts to fall earlier than a Moog
/// ladder and steepens more gradually, and it rings at its cutoff. The feedback
/// loses its lowest sounds, and is solved within each sample. The input of the ladder saturates, which
/// bounds the oscillation.
#[derive(Clone)]
pub struct DiodeLadder {
    /// The last level of each stage. As these are sound levels, they release
    /// nothing when the cutoff falls.
    levels: [f64; STAGES],
    /// The last saturated input.
    driven: f64,
    /// How far a stage moves towards its neighbours in half a sample.
    rate: f64,
    /// How much of what it already holds each stage keeps in its new level.
    keeps: [f64; STAGES],
    /// How much of the next stage's level each stage takes on.
    shares: [f64; STAGES],
    feedback: f64,
    makeup: f64,
    /// What the low cut in the loop takes out of the feedback.
    loop_lows: f64,
    /// How much of a sudden change that low cut passes on at once.
    loop_passes: f64,
    sample_rate: f64,
}

impl DiodeLadder {
    pub fn new(sample_rate: f64) -> Self {
        let mut filter = Self {
            levels: [0.0; STAGES],
            driven: 0.0,
            rate: 0.0,
            keeps: [0.0; STAGES],
            shares: [0.0; STAGES],
            feedback: 0.0,
            makeup: 1.0,
            loop_lows: 0.0,
            loop_passes: 1.0 / (1.0 + (std::f64::consts::PI * LOOP_LOW_CUT_HZ / sample_rate).tan()),
            sample_rate,
        };
        filter.set_cutoff_hz(1000.0);
        filter
    }

    fn set_cutoff_hz(&mut self, hz: f64) {
        let normalized = (hz / self.sample_rate).clamp(0.0, MAX_NORMALIZED_CUTOFF);
        self.rate = (std::f64::consts::PI * normalized).tan() / OSCILLATION_RATE_SQUARED.sqrt();
        // The first stage has one neighbour, the others two.
        let mut pull = self.rate;
        for (keep, share) in self.keeps.iter_mut().zip(&mut self.shares) {
            *keep = 1.0 / (1.0 + pull);
            *share = self.rate * *keep;
            pull = self.rate * (2.0 - *share);
        }
    }

    /// How each stage's level would change by itself, given the ladder's input.
    fn pull(&self, driven: f64) -> [f64; STAGES] {
        let [first, second, third, fourth] = self.levels;
        [
            driven - first + second,
            first - 2.0 * second + third,
            second - 2.0 * third + fourth,
            third - 2.0 * fourth,
        ]
    }

    /// Solves `drive = target - feedback * low_cut(held + through * tanh(drive))`. The
    /// search starts between zero and the answer, where the curve bends such
    /// that Newton's method closes in from that side without overshooting.
    fn solve_drive(&self, target: f64, held: f64, through: f64) -> f64 {
        let feedback = self.feedback * self.loop_passes;
        let target = target - feedback * (held - self.loop_lows);
        let through = feedback * through;
        let mut drive = target / (1.0 + through);
        for _ in 0..SOLVER_STEPS {
            let saturated = drive.tanh();
            let error = drive + through * saturated - target;
            drive -= error / (1.0 + through * (1.0 - saturated * saturated));
            if error.abs() < SOLVER_TOLERANCE {
                break;
            }
        }
        drive
    }
}

impl FilterAlgorithm for DiodeLadder {
    /// The trapezoidal rule makes four equations, each linking a stage to its
    /// neighbours. Going up the ladder leaves only the next stage unknown in
    /// each, and coming back down fills them in.
    fn process(&mut self, input: f32) -> f32 {
        let pull = self.pull(self.driven);
        let mut below = 0.0;
        let mut held = [0.0; STAGES];
        for (stage, held) in held.iter_mut().enumerate() {
            let known = self.levels[stage] + self.rate * (pull[stage] + below);
            below = known * self.keeps[stage];
            *held = below;
        }
        let through: f64 = self.shares.iter().product();
        let target = f64::from(input) * self.makeup;
        self.driven = self.solve_drive(target, held[STAGES - 1], through).tanh();

        // The input's own part of each stage shrinks by a share on the way up.
        let mut climbing = self.driven;
        for (held, share) in held.iter_mut().zip(self.shares) {
            climbing *= share;
            *held += climbing;
        }
        let mut above = 0.0;
        for stage in (0..STAGES).rev() {
            above = held[stage] + self.shares[stage] * above;
            if above.abs() < SILENCE {
                above = 0.0;
            }
            self.levels[stage] = above;
        }
        let output = self.levels[STAGES - 1];
        self.loop_lows += 2.0 * (1.0 - self.loop_passes) * (output - self.loop_lows);
        if self.loop_lows.abs() < SILENCE {
            self.loop_lows = 0.0;
        }
        output as f32
    }

    fn reset(&mut self) {
        self.levels = [0.0; STAGES];
        self.driven = 0.0;
        self.loop_lows = 0.0;
    }

    fn set_cutoff(&mut self, hz: f64, _sample_rate: f64) {
        self.set_cutoff_hz(hz);
    }

    fn set_resonance(&mut self, resonance: f64) {
        self.feedback = resonance.clamp(0.0, 1.0) * MAX_FEEDBACK;
        self.makeup = 1.0 + MAKEUP_PER_FEEDBACK * self.feedback;
    }
}

#[cfg(test)]
mod tests;
