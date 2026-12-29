use crate::filter::{BiquadFilter, FilterAlgorithm};

/// Fourth-order Linkwitz-Riley crossover. Unlike a single Butterworth pair, the
/// low and high bands sum to a flat magnitude response at the crossover
/// frequency, so cascading these gives clean multi-band reconstruction.
pub struct LinkwitzRiley4 {
    lp_a: BiquadFilter,
    lp_b: BiquadFilter,
    hp_a: BiquadFilter,
    hp_b: BiquadFilter,
}

impl LinkwitzRiley4 {
    pub fn new(crossover_norm: f64) -> Self {
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let lp_a = BiquadFilter::new_lowpass(crossover_norm, q);
        let lp_b = BiquadFilter::new_lowpass(crossover_norm, q);
        let hp_a = BiquadFilter::new_highpass(crossover_norm, q);
        let hp_b = BiquadFilter::new_highpass(crossover_norm, q);
        Self {
            lp_a,
            lp_b,
            hp_a,
            hp_b,
        }
    }

    pub fn set_crossover(&mut self, crossover_norm: f64) {
        let q = std::f64::consts::FRAC_1_SQRT_2;
        self.lp_a.set_coefficients_lowpass(crossover_norm, q);
        self.lp_b.set_coefficients_lowpass(crossover_norm, q);
        self.hp_a.set_coefficients_highpass(crossover_norm, q);
        self.hp_b.set_coefficients_highpass(crossover_norm, q);
    }

    pub fn process(&mut self, input: f32) -> (f32, f32) {
        let low = self.lp_b.process(self.lp_a.process(input));
        let high = self.hp_b.process(self.hp_a.process(input));
        (low, high)
    }

    // Clears filter state while keeping the prepared crossover frequencies.
    pub fn reset(&mut self) {
        self.lp_a.reset();
        self.lp_b.reset();
        self.hp_a.reset();
        self.hp_b.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft;

    fn run_crossover_combined_response(
        xover: &mut LinkwitzRiley4,
        sample_rate: f64,
        impulse_len: usize,
    ) -> Vec<(f64, f64)> {
        let mut ir = vec![0.0f32; impulse_len];
        ir[0] = 1.0;
        let mut low_out = vec![0.0f32; impulse_len];
        let mut high_out = vec![0.0f32; impulse_len];
        for i in 0..impulse_len {
            let (l, h) = xover.process(ir[i]);
            low_out[i] = l;
            high_out[i] = h;
        }
        let combined: Vec<f32> = low_out
            .iter()
            .zip(high_out.iter())
            .map(|(a, b)| a + b)
            .collect();
        fft::compute_magnitude_response(&combined, sample_rate).bins
    }

    fn magnitude_at(bins: &[(f64, f64)], target_hz: f64) -> f64 {
        bins.iter()
            .min_by(|(a, _), (b, _)| {
                (a - target_hz)
                    .abs()
                    .partial_cmp(&(b - target_hz).abs())
                    .unwrap()
            })
            .map(|&(_, db)| db)
            .unwrap_or(-100.0)
    }

    #[test]
    fn lr4_sum_is_flat_at_crossover() {
        let sample_rate = 48000.0;
        let crossover_hz = 2000.0;
        let crossover_norm = crossover_hz / sample_rate;
        let mut xover = LinkwitzRiley4::new(crossover_norm);
        let combined = run_crossover_combined_response(&mut xover, sample_rate, 8192);
        let sum_db = magnitude_at(&combined, crossover_hz);
        assert!(
            sum_db > -1.0,
            "LR4 sum at crossover: expected ~0 dB, got {sum_db:.1} dB"
        );
    }

    #[test]
    fn lr4_bands_each_pass_half_the_amplitude_at_the_crossover_and_sum_flat() {
        const SAMPLE_RATE_HZ: f64 = 48_000.0;
        const CROSSOVER_HZ: f64 = 1_000.0;
        const FRAMES: usize = 48_000;
        let mut xover = LinkwitzRiley4::new(CROSSOVER_HZ / SAMPLE_RATE_HZ);
        let response: Vec<(f32, f32)> = (0..FRAMES)
            .map(|frame| xover.process(if frame == 0 { 1.0 } else { 0.0 }))
            .collect();
        let level_db = |hz: f64, band: fn(&(f32, f32)) -> f32| {
            let (re, im) =
                response
                    .iter()
                    .enumerate()
                    .fold((0.0, 0.0), |(re, im), (frame, sample)| {
                        let phase = std::f64::consts::TAU * hz * frame as f64 / SAMPLE_RATE_HZ;
                        let sample = f64::from(band(sample));
                        (re + sample * phase.cos(), im - sample * phase.sin())
                    });
            20.0 * re.hypot(im).log10()
        };

        // Two Butterworth sections in series, each half the power (-3.01 dB).
        for (name, band) in [
            ("low", (|bands| bands.0) as fn(&(f32, f32)) -> f32),
            ("high", |bands| bands.1),
        ] {
            let level = level_db(CROSSOVER_HZ, band);
            assert!(
                (level + 6.02).abs() < 0.05,
                "because the {name} band passes half the amplitude, got {level:.2} dB"
            );
        }
        for hz in [50.0, 500.0, CROSSOVER_HZ, 2_000.0, 15_000.0] {
            let sum = level_db(hz, |bands| bands.0 + bands.1);
            assert!(
                sum.abs() < 0.05,
                "because the bands are in phase, their sum is flat at {hz} Hz, got {sum:.2} dB"
            );
        }
    }

    #[test]
    fn lr4_crossover_extremes() {
        let mut xover = LinkwitzRiley4::new(0.0);
        let (l, h) = xover.process(1.0);
        assert!(!l.is_nan() && !h.is_nan(), "no NaN at crossover=0");

        let mut xover = LinkwitzRiley4::new(0.5);
        for _ in 0..100 {
            let (l, h) = xover.process(1.0);
            assert!(l.is_finite() && h.is_finite(), "finite output");
        }
    }
}
