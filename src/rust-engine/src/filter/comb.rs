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
/// nothing allocates. The tap may sit between whole samples, so the comb
/// plays in tune at any frequency.
pub struct CombFilter {
    delay_line: Vec<f64>,
    write_pos: usize,
    delay_samples: f64,
    max_delay_samples: f64,
    gain: f64,
    comb_type: CombType,
}

impl CombFilter {
    /// The most feedback a comb accepts while staying bounded.
    pub const MAX_GAIN: f64 = 0.99;

    /// The shortest delay a comb can hold: a feedback comb cannot return a
    /// sample in the frame that produces it.
    pub const MIN_DELAY_SAMPLES: f64 = 1.0;

    /// The shortest delay read with four points. The earliest of the four is
    /// one sample nearer than the delay, and must itself be at least
    /// `MIN_DELAY_SAMPLES` old.
    const MIN_FOUR_POINT_DELAY_SAMPLES: f64 = 2.0;

    /// Samples held beyond the longest delay, for the two points a four-point
    /// read takes from further back than the delay itself.
    const READ_AHEAD_SAMPLES: usize = 2;

    /// The delay of the lowest cutoff at `sample_rate`: the longest the cutoff
    /// control can ask for.
    pub fn max_delay_samples(sample_rate: f64) -> f64 {
        Self::delay_samples_for_hz(MIN_CUTOFF_HZ, sample_rate)
    }

    /// One period of `hz` in samples, and never less than one sample.
    fn delay_samples_for_hz(hz: f64, sample_rate: f64) -> f64 {
        (sample_rate / hz.max(MIN_CUTOFF_HZ)).max(Self::MIN_DELAY_SAMPLES)
    }

    /// Builds the comb with room for the longest delay its cutoff range allows
    /// at `sample_rate`, so later delay changes never allocate.
    pub fn new(sample_rate: f64, delay_samples: f64, gain: f64, comb_type: CombType) -> Self {
        let delay_samples = delay_samples.max(Self::MIN_DELAY_SAMPLES);
        let max_delay_samples = Self::max_delay_samples(sample_rate).max(delay_samples);
        let line_length = max_delay_samples.ceil() as usize + Self::READ_AHEAD_SAMPLES;
        Self {
            delay_line: vec![0.0; line_length],
            write_pos: 0,
            delay_samples,
            max_delay_samples,
            gain: gain.clamp(0.0, Self::MAX_GAIN),
            comb_type,
        }
    }

    /// Changes the delay, held to the length reserved when the comb was built.
    /// A delay that is not a number becomes the shortest delay.
    pub fn set_delay(&mut self, samples: f64) {
        self.delay_samples = samples
            .max(Self::MIN_DELAY_SAMPLES)
            .min(self.max_delay_samples);
    }

    #[cfg(test)]
    pub fn delay_samples(&self) -> f64 {
        self.delay_samples
    }

    /// The sample stored `age` frames ago; the newest is one frame old.
    fn held(&self, age: usize) -> f64 {
        let line_length = self.delay_line.len();
        self.delay_line[(self.write_pos + line_length - age) % line_length]
    }

    /// The line read `delay_samples` back. A whole-sample delay returns the
    /// stored sample exactly. Between samples, four points around the delay are
    /// weighed by third-order Lagrange interpolation, which never raises the
    /// level of any frequency while the delay lies between its two middle
    /// points, so feedback stays bounded. Under two samples there is no room
    /// for the nearer point and the read is linear.
    fn delayed(&self) -> f64 {
        let whole = self.delay_samples.floor();
        let fraction = self.delay_samples - whole;
        let age = whole as usize;
        if self.delay_samples < Self::MIN_FOUR_POINT_DELAY_SAMPLES {
            return (1.0 - fraction) * self.held(age) + fraction * self.held(age + 1);
        }
        // Position of the delay among points at 0, 1, 2 and 3, the first of
        // which is one sample nearer than the whole part of the delay.
        let x = fraction + 1.0;
        let weights = [
            -(x - 1.0) * (x - 2.0) * (x - 3.0) / 6.0,
            x * (x - 2.0) * (x - 3.0) / 2.0,
            -x * (x - 1.0) * (x - 3.0) / 2.0,
            x * (x - 1.0) * (x - 2.0) / 6.0,
        ];
        weights
            .iter()
            .enumerate()
            .map(|(point, weight)| weight * self.held(age - 1 + point))
            .sum()
    }

    pub fn set_gain(&mut self, gain: f64) {
        self.gain = gain.clamp(0.0, Self::MAX_GAIN);
    }
}

impl FilterAlgorithm for CombFilter {
    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.delayed();
        let x = input as f64;

        let (stored, output) = match self.comb_type {
            CombType::Feedforward => (x, x + self.gain * delayed),
            CombType::Feedback => (x + self.gain * delayed, delayed),
        };
        self.delay_line[self.write_pos] = stored;
        self.write_pos = (self.write_pos + 1) % self.delay_line.len();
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
