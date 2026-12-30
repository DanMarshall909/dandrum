//! The saw and square of a small transistor synth, after the service schematic
//! of the TB-303. The saw falls at a steady rate and jumps back up. One
//! transistor turns it into a square: it switches on, not quite suddenly, when
//! the saw has fallen far enough below the charge of a capacitor, and that
//! charge depends on how long it was on before. So the pulse narrows and
//! changes its shape as the pitch rises.
//!
//! Runs at twice the sample rate, and rounds each jump off over two samples, so
//! that neither wave folds its harmonics back down.

use crate::filter::HalfBand;

/// Volts at the output of the oscillator. These and `GAIN` are fitted to the
/// shape and loudness of the recorded square. The schematic says 12 and 5.5.
const SAW_TOP: f64 = 10.987;
const SAW_BOTTOM: f64 = 5.348;
/// The base resistor, and the resistor and capacitor beside it.
const BASE_OHMS: f64 = 100e3;
const SPEEDUP_OHMS: f64 = 10e3;
const SPEEDUP_FARADS: f64 = 10e-9;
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
        let increment = (f64::from(frequency) * self.step_seconds).clamp(0.0, HIGHEST_INCREMENT);
        let mut position = f64::from(*phase);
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

struct SquareShaper {
    step_seconds: f64,
    /// How well the base conducts, alone and with the capacitor beside it.
    speedup_siemens: f64,
    base_siemens: f64,
    /// Moves the switch-on point for the gain and leakage of the transistor.
    switch_on: f64,
    emitter: f64,
    speedup_charge: f64,
    mean: f64,
    /// How far the output stood above `LOW` in the last step.
    height: f64,
    /// How far it fell at the last jump.
    fallen: f64,
}

impl SquareShaper {
    fn new(step_seconds: f64) -> Self {
        let speedup_siemens = 1.0 / (SPEEDUP_OHMS + step_seconds / SPEEDUP_FARADS);
        let base_siemens = 1.0 / BASE_OHMS + speedup_siemens;
        Self {
            step_seconds,
            speedup_siemens,
            base_siemens,
            switch_on: (LEAKAGE_AMPS / GAIN / (base_siemens * THERMAL_VOLTS)).ln(),
            emitter: SETTLED_EMITTER,
            speedup_charge: 0.0,
            mean: SETTLED_MEAN,
            height: 0.0,
            fallen: 0.0,
        }
    }

    fn next(&mut self, phase: f64, increment: f64) -> f64 {
        if phase < increment {
            self.fallen = self.height;
        }
        self.step(SAW_TOP - (SAW_TOP - SAW_BOTTOM) * phase);
        let jump = if phase < increment {
            self.fallen
        } else {
            self.height
        };
        let volts = LOW + self.height - jump / 2.0 * rounded_jump(phase, increment);
        self.mean += (volts - self.mean) * self.step_seconds / COUPLING_SECONDS;
        // Upside down, as `CircuitWave::Saw` is.
        (self.mean - volts) / VOLTS_PER_UNIT
    }

    /// One step of the circuit with the saw at `saw` volts.
    fn step(&mut self, saw: f64) {
        let undriven_base = (saw / BASE_OHMS + (saw - self.speedup_charge) * self.speedup_siemens)
            / self.base_siemens;
        let base_amps = self.base_siemens
            * THERMAL_VOLTS
            * wright_omega((self.emitter - undriven_base) / THERMAL_VOLTS + self.switch_on);
        let most_amps = (self.emitter - SATURATED - LOW) / COLLECTOR_OHMS;
        let collector_amps = (GAIN * base_amps).min(most_amps).max(0.0);
        let base = undriven_base + base_amps / self.base_siemens;
        self.speedup_charge +=
            (saw - base - self.speedup_charge) * self.speedup_siemens * self.step_seconds
                / SPEEDUP_FARADS;
        self.emitter += ((SUPPLY - self.emitter) / EMITTER_OHMS - collector_amps - base_amps)
            * self.step_seconds
            / EMITTER_FARADS;
        self.height = COLLECTOR_OHMS * collector_amps;
    }
}

/// The `w` for which `w + ln(w) = z`. A transistor behind a resistor draws
/// current in proportion to it: almost none, then a soft corner, then a line.
fn wright_omega(z: f64) -> f64 {
    /// Below this `w` is `exp(z)` to nine digits.
    const TINY: f64 = -20.0;
    const NEWTON_STEPS: usize = 3;
    if z < TINY {
        return z.exp();
    }
    let guess = if z > 1.0 {
        z - z.ln()
    } else {
        z.exp() / (1.0 + 0.6 * z.exp())
    };
    (0..NEWTON_STEPS).fold(guess, |w, _| w - (w + w.ln() - z) * w / (1.0 + w))
}

#[cfg(test)]
mod tests;
