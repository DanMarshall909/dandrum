//! The Moog ladder with adjustments inside it, solved within each sample.

use super::{MAX_NORMALIZED_CUTOFF, MoogLadder, STAGES};
use crate::filter::{CutPlace, FilterAdjustment, FilterAlgorithm, SaturatePlace, SaturationShape};

/// `amount` at 1 drives a shape by this less one, about 24 dB.
const DRIVE_RANGE: f64 = 17.0;
/// An error this small is gone after one more step, which is always taken so
/// that a fading sound goes on fading.
const SOLVER_TOLERANCE: f64 = 1e-7;
/// Bounds the work of a sample; most need two to four steps. Where Newton's
/// method stops closing in, a step halves the interval that holds the answer.
const SOLVER_STEPS: usize = 40;

/// A signal, and how fast it follows the ladder's input within the sample.
#[derive(Clone, Copy)]
struct Traced {
    value: f64,
    slope: f64,
}

impl Traced {
    fn constant(value: f64) -> Self {
        Self { value, slope: 0.0 }
    }

    fn scaled(self, gain: f64) -> Self {
        Self {
            value: self.value * gain,
            slope: self.slope * gain,
        }
    }
}

/// What a saturation keeps the same as its amount rises.
#[derive(Clone, Copy)]
enum Keeps {
    /// The level of a full-scale sound, so that the filter does not go quiet.
    FullScale,
    /// The level of a quiet sound, if there is no bias. The shape is then
    /// nowhere steeper than 1, so inside the loop it cannot add resonance.
    QuietSound,
}

#[derive(Clone)]
struct Saturation {
    shape: SaturationShape,
    keeps: Keeps,
    amount: f64,
    bias: f64,
    /// Zero when the sound passes unchanged.
    drive: f64,
    /// Where silence sits on the shape.
    rest: f64,
    makeup: f64,
}

impl Saturation {
    fn new(shape: SaturationShape, keeps: Keeps, amount: f64, bias: f64) -> Self {
        let mut saturation = Self {
            shape,
            keeps,
            amount,
            bias,
            drive: 0.0,
            rest: 0.0,
            makeup: 1.0,
        };
        saturation.retune();
        saturation
    }

    fn retune(&mut self) {
        self.drive = DRIVE_RANGE.powf(self.amount) - 1.0;
        if self.drive > 0.0 {
            self.rest = self.bend(self.drive * self.bias).value;
            self.makeup = 1.0
                / match self.keeps {
                    Keeps::QuietSound => self.drive,
                    Keeps::FullScale => [-1.0, 1.0]
                        .map(|peak| self.bend(self.drive * (peak + self.bias)).value - self.rest)
                        .into_iter()
                        .fold(0.0, |loudest, peak| f64::max(loudest, peak.abs())),
                };
        }
    }

    /// The shape itself, with its own slope.
    fn bend(&self, sample: f64) -> Traced {
        let (value, slope) = match self.shape {
            SaturationShape::Smooth => {
                let value = sample.tanh();
                (value, 1.0 - value * value)
            }
            SaturationShape::Hard if sample.abs() < 1.0 => (sample, 1.0),
            SaturationShape::Hard => (sample.signum(), 0.0),
            SaturationShape::Diode => (sample.asinh(), 1.0 / sample.hypot(1.0)),
        };
        Traced { value, slope }
    }

    fn apply(&self, input: Traced) -> Traced {
        if self.drive == 0.0 {
            return input;
        }
        let bent = self.bend(self.drive * (input.value + self.bias));
        Traced {
            value: (bent.value - self.rest) * self.makeup,
            slope: bent.slope * self.drive * self.makeup * input.slope,
        }
    }
}

/// A one-pole cut, holding sound levels as the ladder's stages do.
#[derive(Clone)]
struct Cut {
    keeps_low: bool,
    frequency: f64,
    warped: f64,
    last_input: f64,
    /// The last output of the low pass that both kinds are made from.
    last_low: f64,
}

impl Cut {
    fn new(keeps_low: bool, frequency: f64, sample_rate: f64) -> Self {
        let mut cut = Self {
            keeps_low,
            frequency,
            warped: 0.0,
            last_input: 0.0,
            last_low: 0.0,
        };
        cut.retune(sample_rate);
        cut
    }

    fn retune(&mut self, sample_rate: f64) {
        let normalized = (self.frequency / sample_rate).min(MAX_NORMALIZED_CUTOFF);
        self.warped = (std::f64::consts::PI * normalized).tan();
    }

    fn low(&self, input: Traced) -> Traced {
        one_pole(self.warped, input, self.last_input, self.last_low)
    }

    fn apply(&self, input: Traced) -> Traced {
        let low = self.low(input);
        if self.keeps_low {
            low
        } else {
            Traced {
                value: input.value - low.value,
                slope: input.slope - low.slope,
            }
        }
    }

    /// Takes `input` as this sample's and moves on to the next.
    fn advance(&mut self, input: f64) {
        self.last_low = self.low(Traced::constant(input)).value;
        self.last_input = input;
    }
}

/// The bilinear one-pole low pass.
fn one_pole(warped: f64, input: Traced, last_input: f64, last_output: f64) -> Traced {
    let gain = warped / (1.0 + warped);
    let held = last_output + warped * (last_input - last_output);
    Traced {
        value: held + gain * (input.value - held),
        slope: gain * input.slope,
    }
}

#[derive(Clone)]
enum Adjuster {
    Saturate(SaturatePlace, Saturation),
    Cut(CutPlace, Cut),
    BassCompensation(f64),
}

impl Adjuster {
    fn new(adjustment: &FilterAdjustment, sample_rate: f64) -> Self {
        match adjustment {
            FilterAdjustment::Saturate {
                at,
                shape,
                amount,
                bias,
                ..
            } => {
                let keeps = match at {
                    SaturatePlace::Input | SaturatePlace::Output => Keeps::FullScale,
                    SaturatePlace::Feedback | SaturatePlace::Stages => Keeps::QuietSound,
                };
                Self::Saturate(*at, Saturation::new(*shape, keeps, *amount, *bias))
            }
            FilterAdjustment::LowCut { at, frequency, .. } => {
                Self::Cut(*at, Cut::new(false, *frequency, sample_rate))
            }
            FilterAdjustment::HighCut { at, frequency, .. } => {
                Self::Cut(*at, Cut::new(true, *frequency, sample_rate))
            }
            FilterAdjustment::BassCompensation { amount, .. } => Self::BassCompensation(*amount),
        }
    }

    fn set(&mut self, input: usize, value: f64, sample_rate: f64) {
        match self {
            Self::Saturate(_, saturation) => {
                let setting = match input {
                    0 => &mut saturation.amount,
                    _ => &mut saturation.bias,
                };
                if *setting != value {
                    *setting = value;
                    saturation.retune();
                }
            }
            Self::Cut(_, cut) => {
                if cut.frequency != value {
                    cut.frequency = value;
                    cut.retune(sample_rate);
                }
            }
            Self::BassCompensation(amount) => *amount = value,
        }
    }

    /// Runs `input` through this adjuster if it acts at `saturate` or `cut`,
    /// the two names of one place. `advance` ends the sample.
    fn pass(
        &mut self,
        saturate: SaturatePlace,
        cut: CutPlace,
        input: Traced,
        advance: bool,
    ) -> Traced {
        match self {
            Self::Saturate(at, saturation) if *at == saturate => saturation.apply(input),
            Self::Cut(at, filter) if *at == cut => {
                let output = filter.apply(input);
                if advance {
                    filter.advance(input.value);
                }
                output
            }
            _ => input,
        }
    }
}

/// A Moog ladder whose signal passes the adjusters listed for each place. With
/// none of them it is the plain [`MoogLadder`].
#[derive(Clone)]
pub struct AdjustedMoogLadder {
    /// Holds the tuning. Its own levels stay unused.
    ladder: MoogLadder,
    adjusters: Box<[Adjuster]>,
    /// For each added control input, its adjuster and its place among that
    /// adjuster's inputs.
    inputs: Box<[(usize, usize)]>,
    /// The last input and output of each stage.
    stages: [(f64, f64); STAGES],
    /// The last solved input of the ladder, where the next search starts.
    drive: f64,
    /// The most steps any sample has needed.
    #[cfg(test)]
    most_steps: usize,
}

impl AdjustedMoogLadder {
    pub fn new(sample_rate: f64, adjustments: &[FilterAdjustment]) -> Self {
        Self {
            ladder: MoogLadder::new(sample_rate),
            adjusters: adjustments
                .iter()
                .map(|adjustment| Adjuster::new(adjustment, sample_rate))
                .collect(),
            inputs: adjustments
                .iter()
                .enumerate()
                .flat_map(|(adjuster, adjustment)| {
                    (0..adjustment.inputs().len()).map(move |input| (adjuster, input))
                })
                .collect(),
            stages: [(0.0, 0.0); STAGES],
            drive: 0.0,
            #[cfg(test)]
            most_steps: 0,
        }
    }

    fn pass(
        &mut self,
        saturate: SaturatePlace,
        cut: CutPlace,
        input: Traced,
        advance: bool,
    ) -> Traced {
        self.adjusters.iter_mut().fold(input, |sample, adjuster| {
            adjuster.pass(saturate, cut, sample, advance)
        })
    }

    /// The four stages for a given ladder input, with their saturated inputs.
    fn run_stages(&self, drive: f64) -> ([(f64, f64); STAGES], Traced) {
        let value = drive.tanh();
        let mut sample = Traced {
            value,
            slope: 1.0 - value * value,
        };
        let stages = self.stages.map(|(last_input, last_output)| {
            for adjuster in &self.adjusters {
                if let Adjuster::Saturate(SaturatePlace::Stages, saturation) = adjuster {
                    sample = saturation.apply(sample);
                }
            }
            let input = sample.value;
            sample = one_pole(self.ladder.warped, sample, last_input, last_output);
            (input, sample.value)
        });
        (stages, sample)
    }

    /// Finds the ladder input that equals `target` less its own feedback.
    /// Nothing in the loop ever falls as its input rises, so the error has a
    /// slope of at least 1: the answer is no further away than the error.
    fn solve(&mut self, target: f64) -> f64 {
        let mut drive = self.drive;
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        let mut last_error = f64::INFINITY;
        for _step in 1..=SOLVER_STEPS {
            #[cfg(test)]
            {
                self.most_steps = self.most_steps.max(_step);
            }
            let (_, output) = self.run_stages(drive);
            let feedback = self
                .pass(SaturatePlace::Feedback, CutPlace::Feedback, output, false)
                .scaled(self.ladder.feedback);
            let error = drive + feedback.value - target;
            if error > 0.0 {
                high = drive;
                low = low.max(drive - error);
            } else {
                low = drive;
                high = high.min(drive - error);
            }
            let step = drive - error / (1.0 + feedback.slope);
            if error.abs() < SOLVER_TOLERANCE {
                drive = step;
                break;
            }
            // A flat loop puts the exact answer on the edge of the interval.
            let closing_in = error.abs() <= last_error / 2.0;
            drive = if closing_in && step >= low && step <= high {
                step
            } else {
                low + (high - low) / 2.0
            };
            last_error = error.abs();
        }
        drive
    }
}

impl FilterAlgorithm for AdjustedMoogLadder {
    fn process(&mut self, input: f32) -> f32 {
        let compensation: f64 = self
            .adjusters
            .iter()
            .map(|adjuster| match adjuster {
                Adjuster::BassCompensation(amount) => *amount,
                _ => 0.0,
            })
            .sum();
        let input = Traced::constant(f64::from(input));
        let input = self.pass(SaturatePlace::Input, CutPlace::Input, input, true);
        // Feedback of `k` leaves `1 / (1 + k)` of the bass.
        let target = input.value * (1.0 + compensation * self.ladder.feedback);

        self.drive = self.solve(target);
        let (stages, output) = self.run_stages(self.drive);
        self.stages = stages;
        self.pass(SaturatePlace::Feedback, CutPlace::Feedback, output, true);
        self.pass(SaturatePlace::Output, CutPlace::Output, output, true)
            .value as f32
    }

    fn reset(&mut self) {
        self.stages = [(0.0, 0.0); STAGES];
        self.drive = 0.0;
        for adjuster in &mut self.adjusters {
            if let Adjuster::Cut(_, cut) = adjuster {
                cut.last_input = 0.0;
                cut.last_low = 0.0;
            }
        }
    }

    fn set_cutoff(&mut self, hz: f64, _sample_rate: f64) {
        self.ladder.set_cutoff(hz);
    }

    fn set_resonance(&mut self, resonance: f64) {
        self.ladder.set_resonance(resonance);
    }

    fn set_adjustment(&mut self, input: usize, value: f32) {
        let (adjuster, input) = self.inputs[input];
        self.adjusters[adjuster].set(input, f64::from(value), self.ladder.sample_rate);
    }
}

#[cfg(test)]
mod tests;
