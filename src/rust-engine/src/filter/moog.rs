use super::FilterAlgorithm;

mod adjusted;

pub use adjusted::AdjustedMoogLadder;

const STAGES: usize = 4;
/// The feedback at full resonance. A four-pole ladder sustains its own
/// oscillation from 4.0, which it reaches at a resonance of about 0.95.
const MAX_FEEDBACK: f64 = 4.2;
/// Newton steps that solve the feedback loop for each sample. Two leave an
/// error far below audibility at any setting held for more than a sample.
const SOLVER_STEPS: usize = 2;
/// The highest cutoff, as a part of the sample rate.
const MAX_NORMALIZED_CUTOFF: f64 = 0.49;

/// A four-pole ladder low-pass that solves its feedback loop within each sample
/// (zero-delay feedback), so it resonates and oscillates at its cutoff instead
/// of below it. The input of the ladder saturates, which bounds the oscillation.
#[derive(Clone)]
pub struct MoogLadder {
    /// The last input of the first stage, then the last output of each stage.
    /// Unlike an integrator's stored value these are sound levels, so they
    /// release nothing when the cutoff falls.
    levels: [f64; STAGES + 1],
    /// The cutoff as the bilinear transform needs it.
    warped: f64,
    /// How much of a stage's input reaches its output within the sample.
    stage_gain: f64,
    feedback: f64,
    sample_rate: f64,
}

impl MoogLadder {
    pub fn new(sample_rate: f64) -> Self {
        let mut filter = Self {
            levels: [0.0; STAGES + 1],
            warped: 0.0,
            stage_gain: 0.0,
            feedback: 0.0,
            sample_rate,
        };
        filter.set_cutoff(1000.0);
        filter
    }

    pub fn set_cutoff(&mut self, hz: f64) {
        let normalized = (hz / self.sample_rate).clamp(0.0, MAX_NORMALIZED_CUTOFF);
        self.warped = (std::f64::consts::PI * normalized).tan();
        self.stage_gain = self.warped / (1.0 + self.warped);
    }

    pub fn set_resonance(&mut self, resonance: f64) {
        self.feedback = resonance.clamp(0.0, 1.0) * MAX_FEEDBACK;
    }

    /// Solves `drive = input - feedback * output(tanh(drive))`. The output is
    /// `held + through * tanh(drive)`, so the slope is never below 1 and
    /// Newton's method converges from the unsaturated solution.
    fn solve_drive(&self, input: f64, held: &[f64; STAGES]) -> f64 {
        let gain = self.stage_gain;
        let held = held
            .iter()
            .fold(0.0, |held, stage| gain * held + (1.0 - gain) * stage);
        let through = self.feedback * gain.powi(STAGES as i32);
        let target = input - self.feedback * held;
        let mut drive = target / (1.0 + through);
        for _ in 0..SOLVER_STEPS {
            let saturated = drive.tanh();
            let error = drive + through * saturated - target;
            drive -= error / (1.0 + through * (1.0 - saturated * saturated));
        }
        drive
    }
}

impl FilterAlgorithm for MoogLadder {
    fn process(&mut self, input: f32) -> f32 {
        let held: [f64; STAGES] = std::array::from_fn(|stage| {
            let [input, output] = [self.levels[stage], self.levels[stage + 1]];
            output + self.warped * (input - output)
        });
        self.levels[0] = self.solve_drive(input as f64, &held).tanh();
        for (stage, held) in held.into_iter().enumerate() {
            self.levels[stage + 1] = held + (self.levels[stage] - held) * self.stage_gain;
        }
        self.levels[STAGES] as f32
    }

    fn reset(&mut self) {
        self.levels = [0.0; STAGES + 1];
    }

    fn set_cutoff(&mut self, hz: f64, _sample_rate: f64) {
        self.set_cutoff(hz);
    }

    fn set_resonance(&mut self, q: f64) {
        self.set_resonance(q);
    }
}
