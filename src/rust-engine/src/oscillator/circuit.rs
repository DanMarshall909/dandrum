//! The saw and square of a small transistor synth, after the service schematic
//! of the TB-303. The saw falls at a steady rate and jumps back up. One
//! transistor turns it into a square: it switches on, not quite suddenly, when
//! the saw has fallen far enough below the charge of a capacitor, and that
//! charge depends on how long it was on before. So the pulse narrows and
//! changes its shape as the pitch rises.
//!
//! Runs at twice the sample rate, and spreads every sudden change over the two
//! steps around it, so that few harmonics fold back down: below 10 kHz they
//! are more than 60 dB under a note of 1.2 kHz.

use crate::filter::HalfBand;

/// Volts at the output of the oscillator. These and `GAIN` are fitted to the
/// shape and loudness of the recorded square. The schematic says 12 and 5.5.
const SAW_TOP: f64 = 10.987;
const SAW_BOTTOM: f64 = 5.348;
/// The base resistor, and the resistor and capacitor beside it.
const BASE_OHMS: f64 = 100e3;
const SPEEDUP_OHMS: f64 = 10e3;
const SPEEDUP_FARADS: f64 = 10e-9;
/// How well both paths to the base conduct together.
const BASE_SIEMENS: f64 = 1.0 / BASE_OHMS + 1.0 / SPEEDUP_OHMS;
/// The capacitor at the emitter, the resistor that charges it, and its supply.
const EMITTER_FARADS: f64 = 1e-6;
const EMITTER_OHMS: f64 = 22e3;
const SUPPLY: f64 = 12.0;
/// The collector rests here through its resistor.
const LOW: f64 = 5.333;
const COLLECTOR_OHMS: f64 = 10e3;
/// Between emitter and collector when the transistor is fully on.
const SATURATED: f64 = 0.05;
const GAIN: f64 = 153.0;
const LEAKAGE_AMPS: f64 = 1e-14;
const THERMAL_VOLTS: f64 = 0.025_85;
/// Both waves reach the filter through a capacitor that blocks their mean.
const COUPLING_SECONDS: f64 = 0.22;
/// Where a long low C leaves the emitter and the mean of the square.
const SETTLED_EMITTER: f64 = 8.4;
const SETTLED_MEAN: f64 = 6.9;
/// Half the height of the saw is a level of 1.
const VOLTS_PER_UNIT: f64 = (SAW_TOP - SAW_BOTTOM) / 2.0;

const OVERSAMPLING: usize = 2;
/// The fastest cycle: two samples at the higher rate.
const HIGHEST_INCREMENT: f64 = 0.5;
/// How finely to follow the transistor while it switches.
const PARTS_WHILE_SWITCHING: f64 = 16.0;
/// The share of its full current below which the transistor counts as off.
const NEGLIGIBLE: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CircuitWave {
    Saw,
    Square,
}

pub struct CircuitOscillator {
    wave: CircuitWave,
    square: SquareShaper,
    halver: HalfBand,
    step_seconds: f64,
}

impl CircuitOscillator {
    pub fn new(wave: CircuitWave, sample_rate: f32) -> Self {
        let step_seconds = 1.0 / (f64::from(sample_rate) * OVERSAMPLING as f64);
        Self {
            wave,
            square: SquareShaper::new(step_seconds),
            halver: HalfBand::new(),
            step_seconds,
        }
    }

    pub fn reset(&mut self) {
        self.square = SquareShaper::new(self.step_seconds);
        self.halver = HalfBand::new();
    }

    /// The next sample. Moves `phase` on by one sample at `frequency`.
    pub fn next(&mut self, phase: &mut f32, frequency: f32) -> f32 {
        // `clamp` keeps a NaN, and `max` turns it into 0.
        let increment = (f64::from(frequency) * self.step_seconds)
            .clamp(0.0, HIGHEST_INCREMENT)
            .max(0.0);
        // Storing the phase as an f32 can round it up to 1.
        let mut position = f64::from(*phase).fract();
        let pair = std::array::from_fn(|_| {
            let sample = match self.wave {
                CircuitWave::Saw => 2.0 * position - 1.0 - rounded_jump(position, increment),
                CircuitWave::Square => self.square.next(position, increment),
            };
            position += increment;
            if position >= 1.0 {
                position -= 1.0;
            }
            sample
        });
        *phase = position as f32;
        self.halver.halve(pair) as f32
    }
}

/// What to take from a wave that jumps down by 2 at phase 0, so that the jump
/// spreads over the sample before it and the one after.
fn rounded_jump(phase: f64, increment: f64) -> f64 {
    if phase < increment {
        let since = phase / increment;
        -(1.0 - since).powi(2)
    } else if phase > 1.0 - increment {
        let until = (1.0 - phase) / increment;
        (1.0 - until).powi(2)
    } else {
        0.0
    }
}

/// Corrections for sudden changes, for the samples before and after them.
#[derive(Clone, Copy, Default)]
struct Spread {
    before: f64,
    after: f64,
}

impl Spread {
    /// Adds a change by `height` at `time`, from 0 at the sample before it to 1
    /// at the sample after. `rounded_jump` does the same for a known jump.
    fn add(&mut self, height: f64, time: f64) {
        self.before += height * (1.0 - time).powi(2) / 2.0;
        self.after -= height * time.powi(2) / 2.0;
    }
}

struct SquareShaper {
    step_seconds: f64,
    /// Moves the switch-on point for the gain and leakage of the transistor.
    switch_on: f64,
    emitter: f64,
    speedup_charge: f64,
    mean: f64,
    /// How far the output stands above `LOW`.
    height: f64,
    /// The last sample, which still lacks what the next step adds to it.
    waiting: f64,
}

impl SquareShaper {
    fn new(step_seconds: f64) -> Self {
        Self {
            step_seconds,
            switch_on: (LEAKAGE_AMPS / GAIN / (BASE_SIEMENS * THERMAL_VOLTS)).ln(),
            emitter: SETTLED_EMITTER,
            speedup_charge: 0.0,
            mean: SETTLED_MEAN,
            height: 0.0,
            waiting: 0.0,
        }
    }

    /// Moves on by one step from `phase`. Returns the sample at its start.
    fn next(&mut self, phase: f64, increment: f64) -> f64 {
        let mut spread = Spread::default();
        let end = phase + increment;
        if end < 1.0 {
            self.follow([phase, end], [0.0, 1.0], &mut spread);
        } else {
            let jump = ((1.0 - phase) / increment).clamp(0.0, 1.0);
            self.follow([phase, 1.0], [0.0, jump], &mut spread);
            let height = self.height;
            self.advance(SAW_TOP, 0.0);
            spread.add(self.height - height, jump);
            self.follow([0.0, end - 1.0], [jump, 1.0], &mut spread);
        }
        let volts = LOW + self.waiting + spread.before;
        self.waiting = self.height + spread.after;
        self.mean += (volts - self.mean) * self.step_seconds / COUPLING_SECONDS;
        // Upside down, as `CircuitWave::Saw` is.
        (self.mean - volts) / VOLTS_PER_UNIT
    }

    /// Follows the saw between two phases, which it passes at two times.
    fn follow(&mut self, phases: [f64; 2], times: [f64; 2], spread: &mut Spread) {
        let [saw, last_saw] = phases.map(|phase| SAW_TOP - (SAW_TOP - SAW_BOTTOM) * phase);
        let duration = times[1] - times[0];
        let most_amps = self.most_amps();
        let drives = [saw, last_saw].map(|saw| GAIN * self.base_amps(saw));
        let off = drives.iter().all(|&amps| amps < NEGLIGIBLE * most_amps);
        let fully_on = drives.iter().all(|&amps| amps >= most_amps);
        if off || fully_on {
            self.advance(last_saw, duration);
            return;
        }
        let parts = (PARTS_WHILE_SWITCHING * duration).ceil();
        for part in 0..parts as usize {
            let height = self.height;
            let passed = (part + 1) as f64 / parts;
            self.advance(saw + (last_saw - saw) * passed, duration / parts);
            let middle = times[0] + duration * (part as f64 + 0.5) / parts;
            spread.add(self.height - height, middle);
        }
    }

    /// What the base would rest at if the transistor drew no current.
    fn undriven_base(&self, saw: f64) -> f64 {
        saw - self.speedup_charge / (SPEEDUP_OHMS * BASE_SIEMENS)
    }

    fn base_amps(&self, saw: f64) -> f64 {
        let drive = (self.emitter - self.undriven_base(saw)) / THERMAL_VOLTS;
        BASE_SIEMENS * THERMAL_VOLTS * wright_omega(drive + self.switch_on)
    }

    /// What the collector draws when the transistor is fully on.
    fn most_amps(&self) -> f64 {
        (self.emitter - SATURATED - LOW) / COLLECTOR_OHMS
    }

    /// Takes the circuit to `saw` volts over a share of a step.
    fn advance(&mut self, saw: f64, duration: f64) {
        let seconds = duration * self.step_seconds;
        let base_amps = self.base_amps(saw);
        let collector_amps = (GAIN * base_amps).min(self.most_amps()).max(0.0);
        let base = self.undriven_base(saw) + base_amps / BASE_SIEMENS;
        self.speedup_charge +=
            (saw - base - self.speedup_charge) / SPEEDUP_OHMS * seconds / SPEEDUP_FARADS;
        self.emitter += ((SUPPLY - self.emitter) / EMITTER_OHMS - collector_amps - base_amps)
            * seconds
            / EMITTER_FARADS;
        self.height = COLLECTOR_OHMS * collector_amps;
    }
}

/// The `w` for which `w + ln(w) = z`. A transistor behind a resistor draws
/// current in proportion to it: almost none, then a soft corner, then a line.
fn wright_omega(z: f64) -> f64 {
    /// Below this `w` is less than a hundred-thousandth, too little to switch.
    const OFF: f64 = -12.0;
    /// Above this the first guess is so close that one step will do.
    const FULLY_ON: f64 = 20.0;
    if z < OFF {
        return 0.0;
    }
    let refine = |w: f64| w - (w + w.ln() - z) * w / (1.0 + w);
    if z > FULLY_ON {
        return refine(z - z.ln());
    }
    let guess = if z > 1.0 {
        z - z.ln()
    } else {
        z.exp() / (1.0 + 0.6 * z.exp())
    };
    refine(refine(refine(guess)))
}

#[cfg(test)]
mod tests;
