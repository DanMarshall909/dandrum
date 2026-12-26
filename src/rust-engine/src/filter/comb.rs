use super::{FilterAlgorithm, MIN_CUTOFF_HZ};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombType {
    Feedback,
    Feedforward,
}

/// A comb filter over a fixed-length delay line with a moving read tap.
///
/// The line is allocated once for the longest delay the cutoff range allows.
/// Changing the delay only moves the tap, so held samples stay in order and
/// nothing allocates.
pub struct CombFilter {
    delay_line: Vec<f64>,
    write_pos: usize,
    delay_samples: usize,
    gain: f64,
    comb_type: CombType,
}

impl CombFilter {
    /// The most feedback a comb accepts while staying bounded.
    pub const MAX_GAIN: f64 = 0.99;

    /// The delay of the lowest cutoff at `sample_rate`: the longest the cutoff
    /// control can ask for.
    pub fn max_delay_samples(sample_rate: f64) -> usize {
        Self::delay_samples_for_hz(MIN_CUTOFF_HZ, sample_rate)
    }

    /// One period of `hz` in whole samples, and never less than one sample.
    fn delay_samples_for_hz(hz: f64, sample_rate: f64) -> usize {
        ((sample_rate / hz.max(MIN_CUTOFF_HZ)).round() as usize).max(1)
    }

    /// Builds the comb with room for the longest delay its cutoff range allows
    /// at `sample_rate`, so later delay changes never allocate.
    pub fn new(sample_rate: f64, delay_samples: usize, gain: f64, comb_type: CombType) -> Self {
        let delay_samples = delay_samples.max(1);
        let line_length = Self::max_delay_samples(sample_rate).max(delay_samples);
        Self {
            delay_line: vec![0.0; line_length],
            write_pos: 0,
            delay_samples,
            gain: gain.clamp(0.0, Self::MAX_GAIN),
            comb_type,
        }
    }

    /// Changes the delay, held to the length reserved when the comb was built.
    pub fn set_delay(&mut self, samples: usize) {
        self.delay_samples = samples.clamp(1, self.delay_line.len());
    }

    #[cfg(test)]
    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn set_gain(&mut self, gain: f64) {
        self.gain = gain.clamp(0.0, Self::MAX_GAIN);
    }
}

impl FilterAlgorithm for CombFilter {
    fn process(&mut self, input: f32) -> f32 {
        let line_length = self.delay_line.len();
        let read_pos = (self.write_pos + line_length - self.delay_samples) % line_length;
        let delayed = self.delay_line[read_pos];
        let x = input as f64;

        let (stored, output) = match self.comb_type {
            CombType::Feedforward => (x, x + self.gain * delayed),
            CombType::Feedback => (x + self.gain * delayed, delayed),
        };
        self.delay_line[self.write_pos] = stored;
        self.write_pos = (self.write_pos + 1) % line_length;
        output as f32
    }

    fn reset(&mut self) {
        self.delay_line.fill(0.0);
        self.write_pos = 0;
    }

    fn set_cutoff(&mut self, hz: f64, sample_rate: f64) {
        self.set_delay(Self::delay_samples_for_hz(hz, sample_rate));
    }

    fn set_resonance_control(&mut self, control: f32) {
        self.set_gain(control.clamp(0.0, 1.0) as f64 * Self::MAX_GAIN);
    }
}
