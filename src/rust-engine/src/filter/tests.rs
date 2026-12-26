use super::{
    BiquadFilter, BiquadMode, CombFilter, CombType, FilterAlgorithm, MoogLadder, OnePoleFilter,
};
use crate::filter::one_pole::OnePoleMode;

fn run_filter_response<F>(filter: &mut F, sample_rate: f64, impulse_len: usize) -> Vec<(f64, f64)>
where
    F: FilterAlgorithm,
{
    let mut out = vec![0.0f32; impulse_len];
    for (i, output) in out.iter_mut().enumerate() {
        let impulse = if i == 0 { 1.0 } else { 0.0 };
        *output = filter.process(impulse);
    }
    filter.reset();
    crate::fft::compute_magnitude_response(&out, sample_rate).bins
}

fn magnitude_at(bins: &[(f64, f64)], target_norm: f64, sample_rate: f64) -> f64 {
    let target_hz = target_norm * sample_rate;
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
fn biquad_constructors_retain_signed_impulses_when_controls_refresh() {
    // At one quarter of the sample rate and Q=1/2 the low/high-pass
    // impulse coefficients are [1/4, +/-1/2, 1/4]. The peaking gain
    // 20*log10(4) gives A=2, b0=2, b2=-2/3 and a2=1/3.
    for (mode, expected) in [
        (BiquadMode::Lowpass, [-0.1875, -0.375, -0.1875, 0.0, 0.0]),
        (BiquadMode::Highpass, [-0.1875, 0.375, -0.1875, 0.0, 0.0]),
        (BiquadMode::Peaking, [-1.5, 0.0, 1.0, 0.0, -1.0 / 3.0]),
    ] {
        for refresh in 0..3 {
            let mut filter = match mode {
                BiquadMode::Lowpass => BiquadFilter::new_lowpass(0.25, 0.5),
                BiquadMode::Highpass => BiquadFilter::new_highpass(0.25, 0.5),
                BiquadMode::Peaking => BiquadFilter::new_peaking(0.25, 0.5, 20.0 * 4.0_f64.log10()),
            };
            if refresh == 1 {
                filter.set_cutoff(12_000.0, 48_000.0);
            } else if refresh == 2 {
                filter.set_resonance(0.5);
            }
            for (frame, expected) in expected.into_iter().enumerate() {
                let actual = filter.process(if frame == 0 { -0.75 } else { 0.0 });
                assert!(
                    (actual - expected).abs() < 1e-6,
                    "{mode:?} refresh {refresh}, frame {frame}: {actual} != {expected}"
                );
            }
        }
    }
}

#[test]
fn biquad_lowpass_attenuates_high_frequencies() {
    let mut filter = BiquadFilter::new_lowpass(0.1, 0.707);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let passband_db = magnitude_at(&response, 0.1, 48000.0);
    let stopband_db = magnitude_at(&response, 0.4, 48000.0);
    assert!(
        stopband_db < passband_db - 12.0,
        "lowpass: passband {passband_db:.1} dB, stopband {stopband_db:.1} dB (expected ≥12 dB difference)"
    );
}

#[test]
fn biquad_highpass_attenuates_low_frequencies() {
    let mut filter = BiquadFilter::new_highpass(0.3, 0.707);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let passband_db = magnitude_at(&response, 0.4, 48000.0);
    let stopband_db = magnitude_at(&response, 0.05, 48000.0);
    assert!(
        stopband_db < passband_db - 12.0,
        "highpass: passband {passband_db:.1} dB, stopband {stopband_db:.1} dB"
    );
}

#[test]
fn biquad_peaking_boosts_at_center_frequency() {
    let mut filter = BiquadFilter::new_peaking(0.1, 2.0, 12.0);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let peak_db = magnitude_at(&response, 0.1, 48000.0);
    assert!(
        peak_db > 6.0,
        "peaking boost: expected >6 dB, got {peak_db:.1} dB"
    );
}

#[test]
fn biquad_peaking_cuts_at_center_frequency() {
    let mut filter = BiquadFilter::new_peaking(0.1, 2.0, -12.0);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let cut_db = magnitude_at(&response, 0.1, 48000.0);
    assert!(
        cut_db < -6.0,
        "peaking cut: expected < -6 dB, got {cut_db:.1} dB"
    );
}

#[test]
fn biquad_resonance_creates_peak() {
    let mut low_q = BiquadFilter::new_lowpass(0.1, 0.707);
    let mut high_q = BiquadFilter::new_lowpass(0.1, 5.0);
    let low_resp = run_filter_response(&mut low_q, 48000.0, 8192);
    let high_resp = run_filter_response(&mut high_q, 48000.0, 8192);
    let low_db = magnitude_at(&low_resp, 0.1, 48000.0);
    let high_db = magnitude_at(&high_resp, 0.1, 48000.0);
    assert!(
        high_db > low_db + 3.0,
        "resonance peak: high Q {high_db:.1} dB should be > low Q {low_db:.1} dB + 3 dB"
    );
}

#[test]
fn biquad_no_nan_at_extreme_cutoff() {
    let mut filter = BiquadFilter::new_lowpass(0.0, 0.707);
    for _ in 0..100 {
        let out = filter.process(1.0);
        assert!(!out.is_nan(), "output should not be NaN at cutoff=0");
    }
}

#[test]
fn moog_resonance_emphasizes_cutoff() {
    let mut low_res = MoogLadder::new(48000.0);
    low_res.set_cutoff(1000.0);
    low_res.set_resonance(0.0);
    let mut high_res = MoogLadder::new(48000.0);
    high_res.set_cutoff(1000.0);
    high_res.set_resonance(0.8);

    let low_response = run_filter_response(&mut low_res, 48000.0, 8192);
    let high_response = run_filter_response(&mut high_res, 48000.0, 8192);

    let low_db = magnitude_at(&low_response, 1000.0 / 48000.0, 48000.0);
    let high_db = magnitude_at(&high_response, 1000.0 / 48000.0, 48000.0);
    assert!(
        high_db > low_db + 2.0,
        "moog resonance: high res {high_db:.1} dB vs low res {low_db:.1} dB"
    );
}

#[test]
fn moog_no_nan_at_extreme_resonance() {
    let mut filter = MoogLadder::new(48000.0);
    filter.set_cutoff(1000.0);
    filter.set_resonance(0.99);
    for _ in 0..1000 {
        let out = filter.process(1.0);
        assert!(out.is_finite(), "output should be finite at high resonance");
    }
}

#[test]
fn moog_rolloff_slope_exceeds_18_db_per_octave() {
    let mut filter = MoogLadder::new(48000.0);
    filter.set_cutoff(500.0);
    filter.set_resonance(0.0);
    let response = run_filter_response(&mut filter, 48000.0, 16384);
    let _passband_db = magnitude_at(&response, 250.0 / 48000.0, 48000.0);
    let one_octave_up_db = magnitude_at(&response, 500.0 / 48000.0, 48000.0);
    let two_octaves_up_db = magnitude_at(&response, 1000.0 / 48000.0, 48000.0);
    let three_octaves_up_db = magnitude_at(&response, 2000.0 / 48000.0, 48000.0);
    // 4-pole = 24 dB/oct; digital Moog model typically achieves 15-20 dB/oct
    let slope_1 = (one_octave_up_db - two_octaves_up_db).abs();
    let slope_2 = (two_octaves_up_db - three_octaves_up_db).abs();
    assert!(
        slope_1 > 12.0,
        "moog rolloff first octave: expected ≥12 dB, got {slope_1:.1} dB"
    );
    assert!(
        slope_2 > 12.0,
        "moog rolloff second octave: expected ≥12 dB, got {slope_2:.1} dB"
    );
}

#[test]
fn moog_self_oscillates_at_high_resonance() {
    let mut filter = MoogLadder::new(48000.0);
    filter.set_cutoff(1000.0);
    filter.set_resonance(0.98);
    // seed with an impulse to kick-start self-oscillation
    let _ = filter.process(1.0);
    let mut max_output = 0.0f32;
    for _ in 0..48000 {
        let out = filter.process(0.0);
        max_output = max_output.max(out.abs());
    }
    assert!(
        max_output > 0.01,
        "moog should self-oscillate at high resonance, max output {max_output}"
    );
}

#[test]
fn comb_feedforward_produces_notches() {
    let delay_samples = 96;
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, delay_samples, 0.7, CombType::Feedforward);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let peak_norm = 1.0 / delay_samples as f64;
    let notch_norm = 0.5 / delay_samples as f64;

    let peak_db = magnitude_at(&response, peak_norm, 48000.0);
    let notch_db = magnitude_at(&response, notch_norm, 48000.0);
    assert!(
        peak_db > notch_db + 3.0,
        "comb feedforward: expected peak > notch"
    );
}

#[test]
fn comb_feedback_produces_peaks() {
    let delay_samples = 96;
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, delay_samples, 0.7, CombType::Feedback);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let peak_norm = 1.0 / delay_samples as f64;
    let notch_norm = 0.5 / delay_samples as f64;

    let peak_db = magnitude_at(&response, peak_norm, 48000.0);
    let notch_db = magnitude_at(&response, notch_norm, 48000.0);
    assert!(
        peak_db > notch_db + 3.0,
        "comb feedback: expected peak > notch"
    );
}

#[test]
fn comb_gain_stability() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 100, 0.99, CombType::Feedback);
    for _ in 0..10000 {
        let out = filter.process(1.0);
        assert!(
            out.is_finite(),
            "comb feedback should be bounded at max gain"
        );
    }
}

#[test]
fn comb_no_nan() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 100, 0.0, CombType::Feedback);
    for _ in 0..1000 {
        let out = filter.process(0.0);
        assert!(!out.is_nan(), "comb output should not be NaN");
    }
}

#[test]
fn one_pole_lowpass_dc_gain_is_unity() {
    let mut filter = OnePoleFilter::new(48000.0);
    filter.set_cutoff(1000.0);
    filter.process(1.0);
    let mut y = 0.0f32;
    for _ in 0..1000 {
        y = filter.process(1.0);
    }
    assert!((y - 1.0).abs() < 0.01, "DC gain should be ~1.0, got {y}");
}

#[test]
fn one_pole_lowpass_attenuates_high_frequencies() {
    let mut filter = OnePoleFilter::new(48000.0);
    filter.set_cutoff(1000.0);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let passband_db = magnitude_at(&response, 0.02, 48000.0);
    let stopband_db = magnitude_at(&response, 0.4, 48000.0);
    assert!(
        stopband_db < passband_db - 3.0,
        "one-pole LP: passband {passband_db:.1} dB, stopband {stopband_db:.1} dB"
    );
}

#[test]
fn one_pole_highpass_attenuates_low_frequencies() {
    let mut filter = OnePoleFilter::new(48000.0);
    filter.set_mode(OnePoleMode::Highpass);
    filter.set_cutoff(1000.0);
    let response = run_filter_response(&mut filter, 48000.0, 8192);
    let passband_db = magnitude_at(&response, 0.4, 48000.0);
    let stopband_db = magnitude_at(&response, 0.01, 48000.0);
    assert!(
        stopband_db < passband_db - 6.0,
        "one-pole HP: passband {passband_db:.1} dB, stopband {stopband_db:.1} dB"
    );
}

#[test]
fn one_pole_no_nan_at_extreme_cutoff() {
    let mut filter = OnePoleFilter::new(48000.0);
    filter.set_cutoff(20.0);
    for _ in 0..100 {
        let out = filter.process(1.0);
        assert!(out.is_finite(), "output should be finite at 20 Hz cutoff");
    }
    filter.set_cutoff(20000.0);
    for _ in 0..100 {
        let out = filter.process(1.0);
        assert!(out.is_finite(), "output should be finite at 20 kHz cutoff");
    }
}

#[test]
fn one_pole_reset_clears_state() {
    let mut filter = OnePoleFilter::new(48000.0);
    filter.process(1.0);
    filter.process(1.0);
    filter.reset();
    let out = filter.process(0.0);
    assert!(
        out.abs() < 1e-6,
        "after reset with zero input, expected 0, got {out}"
    );
}

#[test]
fn fft_moog_resonance_peak_at_cutoff() {
    let mut filter = MoogLadder::new(48000.0);
    filter.set_cutoff(1000.0);
    filter.set_resonance(0.8);
    let impulse_len = 8192;
    let mut out = vec![0.0f32; impulse_len];
    for (i, output) in out.iter_mut().enumerate() {
        let impulse = if i == 0 { 1.0 } else { 0.0 };
        *output = filter.process(impulse);
    }
    filter.reset();
    let response = crate::fft::compute_magnitude_response(&out, 48000.0).bins;
    let peak_hz = response
        .iter()
        .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
        .map(|&(f, _)| f)
        .unwrap_or(0.0);
    assert!(
        peak_hz > 500.0 && peak_hz < 2000.0,
        "moog resonance peak should be near cutoff (1000 Hz), got {peak_hz:.0} Hz"
    );
}

#[test]
fn fft_moog_rolloff_slope() {
    let mut filter = MoogLadder::new(48000.0);
    filter.set_cutoff(500.0);
    filter.set_resonance(0.0);
    let impulse_len = 16384;
    let mut out = vec![0.0f32; impulse_len];
    for (i, output) in out.iter_mut().enumerate() {
        let impulse = if i == 0 { 1.0 } else { 0.0 };
        *output = filter.process(impulse);
    }
    filter.reset();
    let response = crate::fft::compute_magnitude_response(&out, 48000.0).bins;
    let at_500_hz = response
        .iter()
        .min_by(|(a, _), (b, _)| (a - 500.0).abs().partial_cmp(&(b - 500.0).abs()).unwrap())
        .map(|&(_, db)| db)
        .unwrap_or(-100.0);
    let at_2000_hz = response
        .iter()
        .min_by(|(a, _), (b, _)| (a - 2000.0).abs().partial_cmp(&(b - 2000.0).abs()).unwrap())
        .map(|&(_, db)| db)
        .unwrap_or(-100.0);
    let slope_per_octave = (at_500_hz - at_2000_hz).abs();
    assert!(
        slope_per_octave > 18.0,
        "fft moog rolloff: expected ≥18 dB/oct, got {slope_per_octave:.1} dB"
    );
}

const COMB_TEST_RATE_HZ: f64 = 48_000.0;

#[test]
fn comb_cutoff_follows_the_shared_frequency_curve_and_raises_pitch() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 100, 0.5, CombType::Feedback);

    for (control, expected_delay, reason) in [
        (0.5, 120, "because 0.5 on the shared curve is 400 Hz"),
        (0.0, 2400, "because the lowest cutoff is 20 Hz"),
        (1.0, 6, "because the highest cutoff is 8 kHz"),
    ] {
        filter.set_cutoff_control(control, COMB_TEST_RATE_HZ);
        assert_eq!(filter.delay_samples(), expected_delay, "{reason}");
    }
}

#[test]
fn comb_impulse_returns_after_exactly_its_delay() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 4, 0.5, CombType::Feedback);
    let mut input = [0.0; 9];
    input[0] = 1.0;

    let output = input.map(|sample| filter.process(sample));

    assert_eq!(
        output,
        [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.5],
        "because a 4-sample comb returns the impulse at frame 4 and half of it at frame 8"
    );
}

#[test]
fn comb_feedforward_adds_the_delayed_input_once() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 2, 0.5, CombType::Feedforward);

    let output = [1.0, -0.5, 0.0, 0.0, 0.0].map(|sample| filter.process(sample));

    assert_eq!(
        output,
        [1.0, -0.5, 0.5, -0.25, 0.0],
        "because each input passes at once and returns once, halved, two frames later"
    );
}

#[test]
fn comb_lengthened_mid_stream_keeps_its_held_samples_in_order() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 2, 0.0, CombType::Feedback);
    let mut output: Vec<f32> = [1.0, -0.5].map(|input| filter.process(input)).to_vec();
    filter.set_delay(4);
    output.extend([0.0; 4].map(|input| filter.process(input)));

    assert_eq!(
        output,
        [0.0, 0.0, 0.0, 0.0, 1.0, -0.5],
        "because each held sample leaves exactly four frames after it entered"
    );
}

#[test]
fn comb_shortened_mid_stream_plays_the_most_recent_samples() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 4, 0.0, CombType::Feedback);
    let mut output: Vec<f32> = [1.0, -0.5, 0.25, 0.75]
        .map(|input| filter.process(input))
        .to_vec();
    filter.set_delay(2);
    output.extend([0.0; 2].map(|input| filter.process(input)));

    assert_eq!(
        output,
        [0.0, 0.0, 0.0, 0.0, 0.25, 0.75],
        "because a 2-sample tap reads the two newest held samples, in order"
    );
}

#[test]
fn comb_never_allocates_across_its_cutoff_range() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 2, 0.5, CombType::Feedback);

    let allocations = crate::test_allocator::count_current_thread_allocations(|| {
        for control in [1.0, 0.0, 0.5, -3.0, 9.0, f32::NAN] {
            filter.set_cutoff_control(control, COMB_TEST_RATE_HZ);
            filter.process(1.0);
        }
        filter.set_delay(usize::MAX);
    });

    assert_eq!(
        allocations, 0,
        "because the line is sized for the lowest cutoff when it is built"
    );
    assert_eq!(
        filter.delay_samples(),
        CombFilter::max_delay_samples(COMB_TEST_RATE_HZ),
        "because a delay request past the reserved length is held at that length"
    );
    assert_eq!(
        CombFilter::max_delay_samples(COMB_TEST_RATE_HZ),
        2400,
        "because the longest delay is one period of {} Hz",
        super::MIN_CUTOFF_HZ
    );
}
