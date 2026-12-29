#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    Cubic,
}

/// Older samples that cubic interpolation reads beyond the one asked for.
const SAMPLES_BEYOND_MAX: usize = 2;

pub struct DelayLine {
    buffer: Vec<f32>,
    mask: usize,
    write_head: usize,
    max_delay_samples: usize,
    interpolation: InterpolationMode,
}

impl DelayLine {
    pub fn new(max_delay_ms: f64, sample_rate: f64) -> Self {
        let max_samples = (max_delay_ms * sample_rate / 1000.0).ceil() as usize;
        let capacity = (max_samples + 1 + SAMPLES_BEYOND_MAX).next_power_of_two();
        Self {
            buffer: vec![0.0; capacity],
            mask: capacity - 1,
            write_head: 0,
            max_delay_samples: max_samples,
            interpolation: InterpolationMode::Linear,
        }
    }

    pub fn max_delay_samples(&self) -> usize {
        self.max_delay_samples
    }

    pub fn set_interpolation_mode(&mut self, mode: InterpolationMode) {
        self.interpolation = mode;
    }

    pub fn write(&mut self, sample: f32) {
        self.buffer[self.write_head] = sample;
        self.write_head = (self.write_head + 1) & self.mask;
    }

    pub fn read(&self, delay_samples: f32) -> f32 {
        let delay = delay_samples.max(0.0).min(self.max_delay_samples as f32);
        let int_part = delay.floor() as usize;
        let frac = delay - int_part as f32;

        let read_head = (self.write_head.wrapping_sub(1 + int_part)) & self.mask;

        match self.interpolation {
            InterpolationMode::Linear => self.read_linear(read_head, frac),
            InterpolationMode::Cubic => {
                // Nothing is newer than the newest sample, so it stands in for its neighbour.
                let newer = if int_part == 0 {
                    read_head
                } else {
                    read_head + 1
                };
                self.read_cubic(newer & self.mask, read_head, frac)
            }
        }
    }

    fn read_linear(&self, read_head: usize, frac: f32) -> f32 {
        let a = self.buffer[read_head];
        let b = self.buffer[(read_head.wrapping_sub(1)) & self.mask];
        a + frac * (b - a)
    }

    fn read_cubic(&self, newer: usize, read_head: usize, frac: f32) -> f32 {
        let x0 = self.buffer[newer];
        let x1 = self.buffer[read_head];
        let x2 = self.buffer[(read_head.wrapping_sub(1)) & self.mask];
        let x3 = self.buffer[(read_head.wrapping_sub(2)) & self.mask];

        let f = frac;
        let f2 = f * f;
        let f3 = f2 * f;

        let a = 3.0 * (x1 - x2) + x3 - x0;
        let b = 2.0 * x0 + 4.0 * x2 - 5.0 * x1 - x3;
        let c = x2 - x0;
        let d = x1;

        0.5 * (a * f3 + b * f2 + c * f + 2.0 * d)
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_head = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_delay() -> DelayLine {
        DelayLine::new(100.0, 48000.0)
    }

    #[test]
    fn power_of_two_buffer_sizing() {
        let d = DelayLine::new(2000.0, 48000.0);

        assert_eq!(
            d.buffer.len(),
            131_072,
            "because it is the first power of two that holds 96000 samples"
        );
    }

    #[test]
    fn max_delay_samples_query() {
        let d = create_delay();
        assert_eq!(
            d.max_delay_samples(),
            (100.0_f64 * 48000.0 / 1000.0).ceil() as usize
        );
    }

    #[test]
    fn write_then_integer_delay_read() {
        let mut d = create_delay();
        d.write(1.0);
        d.write(2.0);
        let result = d.read(1.0);
        assert!((result - 1.0).abs() < 1e-6, "expected 1.0, got {}", result);
    }

    #[test]
    fn fractional_delay_linear_interpolation() {
        let mut d = create_delay();
        d.write(1.0);
        d.write(2.0);
        let result = d.read(0.5);
        assert!((result - 1.5).abs() < 1e-6, "expected 1.5, got {}", result);
    }

    #[test]
    fn cubic_interpolation() {
        let mut d = create_delay();
        d.set_interpolation_mode(InterpolationMode::Cubic);
        for sample in [0.0, 0.0, 1.0, 0.0] {
            d.write(sample);
        }

        assert_eq!(
            d.read(0.5),
            0.5625,
            "because the Catmull-Rom midpoint of 0, 0, 1, 0 is 9/16"
        );
    }

    #[test]
    fn cubic_interpolation_next_to_the_newest_sample_ignores_the_oldest() {
        let mut d = DelayLine::new(5.0, 1000.0);
        d.set_interpolation_mode(InterpolationMode::Cubic);
        let capacity = d.buffer.len();
        d.write(1000.0);
        for _ in 1..capacity {
            d.write(1.0);
        }

        assert_eq!(
            d.read(0.5),
            1.0,
            "because every sample near the newest is 1.0"
        );
    }

    #[test]
    fn modulation_shifts_read_position() {
        let mut d = create_delay();
        for i in 0..200 {
            d.write(i as f32);
        }

        assert_eq!(
            d.read(100.0 + 10.0),
            89.0,
            "because 110 samples before the newest, 199, is 89"
        );
    }

    #[test]
    fn modulation_below_zero_reads_the_newest_sample() {
        let mut d = create_delay();
        d.write(7.0);
        d.write(42.0);

        for delay in [0.0, 5.0 - 10.0] {
            assert_eq!(
                d.read(delay),
                42.0,
                "because nothing is newer than a delay of 0, asked for {delay}"
            );
        }
    }

    #[test]
    fn reset_clears_buffer() {
        let mut d = DelayLine::new(5.0, 1000.0);
        let written = d.max_delay_samples() + 1;
        for _ in 0..written {
            d.write(1.0);
        }
        assert_eq!(d.read(2.0), 1.0, "because the slots hold the written level");

        d.reset();

        for delay in 0..written {
            assert_eq!(
                d.read(delay as f32),
                0.0,
                "because reset clears the slot {delay} samples back"
            );
        }
    }

    #[test]
    fn reading_the_maximum_delay_returns_the_sample_written_that_long_ago() {
        for (max_delay_ms, mode) in [
            (4.0, InterpolationMode::Linear),
            (5.0, InterpolationMode::Linear),
            (4.0, InterpolationMode::Cubic),
            (7.0, InterpolationMode::Cubic),
        ] {
            let mut d = DelayLine::new(max_delay_ms, 1000.0);
            d.set_interpolation_mode(mode);
            let max = d.max_delay_samples();
            for i in 0..100 {
                d.write(i as f32);
            }

            assert_eq!(
                d.read(max as f32),
                (99 - max) as f32,
                "because {max} samples before the newest, 99, was written then ({mode:?})"
            );
        }
    }

    #[test]
    fn cubic_interpolation_just_below_the_maximum_delay_follows_a_ramp() {
        let mut d = DelayLine::new(7.0, 1000.0);
        d.set_interpolation_mode(InterpolationMode::Cubic);
        for i in 0..100 {
            d.write(i as f32);
        }

        assert_eq!(
            d.read(6.5),
            92.5,
            "because Catmull-Rom is exact on a straight line, 6.5 before 99"
        );
    }

    #[test]
    fn interpolation_mode_switching() {
        let mut d = create_delay();
        assert_eq!(d.interpolation, InterpolationMode::Linear);
        d.set_interpolation_mode(InterpolationMode::Cubic);
        assert_eq!(d.interpolation, InterpolationMode::Cubic);
    }

    #[test]
    fn wrap_around_does_not_panic() {
        let mut d = DelayLine::new(2.0, 100.0);
        let buf_len = d.buffer.len();
        // Write more samples than the buffer can hold to trigger wrap-around
        for i in 0..buf_len * 3 {
            d.write(i as f32);
        }
        let result = d.read(1.0);
        assert!(!result.is_nan());
    }
}
