//! Runs a filter at twice the sample rate. Its saturation then has room for the
//! harmonics it makes, and its cutoff keeps its shape near the top of hearing.

use super::FilterAlgorithm;

const SECTIONS: usize = 4;
/// Two chains of all-pass sections, each fed every other sample. Their mean is
/// an elliptic half-band low-pass: flat up to 20 kHz at 44.1 kHz, and 85 dB
/// down from as far above the middle of the band as 20 kHz lies below it.
const FIRST_CHAIN: [f64; SECTIONS] = [
    0.053607371449788215,
    0.3722739626885253,
    0.692985132574196,
    0.8939904780156526,
];
const SECOND_CHAIN: [f64; SECTIONS] = [
    0.1934106044138997,
    0.5466409923721743,
    0.8066679197036367,
    0.9658663675911968,
];
/// Far below hearing. Ends a fading tail before its numbers get slow.
const SILENCE: f64 = 1e-30;

#[derive(Clone)]
struct Chain {
    coefficients: [f64; SECTIONS],
    /// The last input of the first section, then the last output of each one.
    levels: [f64; SECTIONS + 1],
}

impl Chain {
    fn new(coefficients: [f64; SECTIONS]) -> Self {
        Self {
            coefficients,
            levels: [0.0; SECTIONS + 1],
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let mut sample = input;
        for (section, coefficient) in self.coefficients.iter().enumerate() {
            let last_input = std::mem::replace(&mut self.levels[section], sample);
            sample = last_input + coefficient * (sample - self.levels[section + 1]);
            if sample.abs() < SILENCE {
                sample = 0.0;
            }
        }
        self.levels[SECTIONS] = sample;
        sample
    }
}

/// The two chains of one conversion between the rates.
#[derive(Clone)]
pub(crate) struct HalfBand([Chain; 2]);

impl HalfBand {
    pub(crate) fn new() -> Self {
        Self([FIRST_CHAIN, SECOND_CHAIN].map(Chain::new))
    }

    fn double(&mut self, sample: f64) -> [f64; 2] {
        self.0.each_mut().map(|chain| chain.process(sample))
    }

    pub(crate) fn halve(&mut self, [earlier, later]: [f64; 2]) -> f64 {
        let [first, second] = &mut self.0;
        (first.process(later) + second.process(earlier)) / 2.0
    }
}

/// The conversions overshoot sudden steps, which could turn the largest `f32`
/// into infinity.
fn narrow(sample: f64) -> f32 {
    sample.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
}

/// `filter`, which was built for [`Oversampled::FACTOR`] times the sample rate.
#[derive(Clone)]
pub struct Oversampled<F> {
    filter: F,
    up: HalfBand,
    down: HalfBand,
}

impl<F: FilterAlgorithm> Oversampled<F> {
    pub const FACTOR: u32 = 2;

    pub fn new(filter: F) -> Self {
        Self {
            filter,
            up: HalfBand::new(),
            down: HalfBand::new(),
        }
    }
}

impl<F: FilterAlgorithm> FilterAlgorithm for Oversampled<F> {
    fn process(&mut self, input: f32) -> f32 {
        let filtered = self
            .up
            .double(f64::from(input))
            .map(|sample| f64::from(self.filter.process(narrow(sample))));
        narrow(self.down.halve(filtered))
    }

    fn reset(&mut self) {
        self.filter.reset();
        self.up = HalfBand::new();
        self.down = HalfBand::new();
    }

    fn set_cutoff(&mut self, hz: f64, sample_rate: f64) {
        self.filter
            .set_cutoff(hz, sample_rate * f64::from(Self::FACTOR));
    }

    fn set_resonance(&mut self, resonance: f64) {
        self.filter.set_resonance(resonance);
    }

    fn set_adjustment(&mut self, input: usize, value: f32) {
        self.filter.set_adjustment(input, value);
    }
}

#[cfg(test)]
mod tests;
