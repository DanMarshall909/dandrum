use super::FilterAlgorithm;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombType {
    Feedback,
    Feedforward,
}

pub struct CombFilter {
    delay_line: Vec<f64>,
    write_pos: usize,
    delay_samples: usize,
    max_delay_samples: usize,
    gain: f64,
    comb_type: CombType,
}

impl CombFilter {
    /// Delay asked for by the lowest and highest cutoff control values.
    pub const MIN_DELAY_MS: f64 = 1.0;
    pub const MAX_DELAY_MS: f64 = 100.0;
    const MS_PER_SECOND: f64 = 1000.0;

    /// The longest delay line the cutoff control can ask for at `sample_rate`.
    pub fn max_delay_samples(sample_rate: f64) -> usize {
        Self::delay_samples_for_ms(Self::MAX_DELAY_MS, sample_rate)
    }

    fn delay_samples_for_ms(delay_ms: f64, sample_rate: f64) -> usize {
        ((sample_rate * delay_ms / Self::MS_PER_SECOND).round() as usize).max(1)
    }

    /// Builds the comb with room for the longest delay its cutoff range allows
    /// at `sample_rate`, so later delay changes never allocate.
    pub fn new(sample_rate: f64, delay_samples: usize, gain: f64, comb_type: CombType) -> Self {
        let size = delay_samples.max(1);
        let max_delay_samples = Self::max_delay_samples(sample_rate).max(size);
        let mut delay_line = Vec::with_capacity(max_delay_samples);
        delay_line.resize(size, 0.0);
        Self {
            delay_line,
            write_pos: 0,
            delay_samples: size,
            max_delay_samples,
            gain: gain.clamp(0.0, 0.99),
            comb_type,
        }
    }

    /// Changes the delay, held to the length reserved when the comb was built.
    pub fn set_delay(&mut self, samples: usize) {
        let new_size = samples.clamp(1, self.max_delay_samples);
        if new_size != self.delay_samples {
            self.delay_line.resize(new_size, 0.0);
            self.delay_samples = new_size;
            self.write_pos %= self.delay_samples;
        }
    }

    pub fn set_gain(&mut self, gain: f64) {
        self.gain = gain.clamp(0.0, 0.99);
    }
}

impl FilterAlgorithm for CombFilter {
    fn process(&mut self, input: f32) -> f32 {
        let read_pos = if self.write_pos >= self.delay_samples - 1 {
            0
        } else {
            self.write_pos + 1
        };
        let delayed = self.delay_line[read_pos];
        let x = input as f64;

        let output = match self.comb_type {
            CombType::Feedforward => x + self.gain * delayed,
            CombType::Feedback => {
                self.delay_line[self.write_pos] = x + self.gain * delayed;
                delayed
            }
        };

        if matches!(self.comb_type, CombType::Feedforward) {
            self.delay_line[self.write_pos] = x;
        }

        self.write_pos = (self.write_pos + 1) % self.delay_samples;
        output as f32
    }

    fn reset(&mut self) {
        self.delay_line.fill(0.0);
        self.write_pos = 0;
    }

    fn set_cutoff_control(&mut self, control: f32, sample_rate: f64) {
        let delay_ms = Self::MIN_DELAY_MS
            + control.clamp(0.0, 1.0) as f64 * (Self::MAX_DELAY_MS - Self::MIN_DELAY_MS);
        self.set_delay(Self::delay_samples_for_ms(delay_ms, sample_rate));
    }

    fn set_resonance_control(&mut self, control: f32) {
        self.set_gain(control.clamp(0.0, 1.0) as f64 * 0.99);
    }
}
