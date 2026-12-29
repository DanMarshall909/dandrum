use super::{
    BiquadFilter, BiquadMode, CombFilter, CombType, FilterAlgorithm, MAX_CUTOFF_HZ, MIN_CUTOFF_HZ,
    MoogLadder, OnePoleFilter,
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

/// Four cascaded one-pole stages each pass `1 / sqrt(1 + r^2)` at `r` times the
/// cutoff, so between four and eight times it the level falls by 23.3 dB. A
/// three-pole filter would fall by 17.5 dB. The cutoffs are low enough that
/// sampling does not flatten the slope.
#[test]
fn moog_rolloff_reaches_four_poles_two_octaves_above_the_cutoff() {
    const SAMPLE_RATE_HZ: f64 = 48_000.0;
    for cutoff_control in [0.1_f32, 0.3] {
        let mut filter = MoogLadder::new(SAMPLE_RATE_HZ);
        filter.set_cutoff_control(cutoff_control, SAMPLE_RATE_HZ);
        filter.set_resonance(0.0);
        let cutoff_hz = MIN_CUTOFF_HZ * (MAX_CUTOFF_HZ / MIN_CUTOFF_HZ).powf(cutoff_control.into());

        let response = impulse_response(&mut filter, 1 << 16);
        let level = |ratio: f64| tone_level_db(&response, ratio * cutoff_hz, SAMPLE_RATE_HZ);
        let slope = level(4.0) - level(8.0);

        assert!(
            (slope - 23.3).abs() < 0.5,
            "because a four-pole ladder falls 23.3 dB over this octave, \
             got {slope:.1} dB at a cutoff of {cutoff_hz:.0} Hz"
        );
    }
}

/// The frequency of the last half of `samples`, from its rising zero crossings,
/// and its peak.
fn settled_oscillation(samples: &[f32], sample_rate: f64) -> (f64, f32) {
    let settled = &samples[samples.len() / 2..];
    let crossings: Vec<f64> = settled
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(frame, pair)| frame as f64 + f64::from(pair[0] / (pair[0] - pair[1])))
        .collect();
    let peak = settled
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    let (Some(first), Some(last)) = (crossings.first(), crossings.last()) else {
        return (0.0, peak);
    };
    let cycles = (crossings.len() - 1) as f64;
    (cycles * sample_rate / (last - first), peak)
}

#[test]
fn moog_sustains_an_oscillation_in_tune_with_its_cutoff() {
    for sample_rate in [44_100.0, 48_000.0, 96_000.0] {
        for cutoff_hz in [200.0, 440.0, 4_000.0, 16_000.0] {
            for resonance in [0.98, 1.0] {
                let mut filter = MoogLadder::new(sample_rate);
                filter.set_cutoff(cutoff_hz);
                filter.set_resonance(resonance);
                let rendered = impulse_response(&mut filter, 2 * sample_rate as usize);

                let (hz, peak) = settled_oscillation(&rendered, sample_rate);
                let cents = 1200.0 * (hz / cutoff_hz).log2();
                assert!(
                    cents.abs() < 1.0,
                    "because the filter plays its cutoff: {cutoff_hz} Hz at {sample_rate} Hz, \
                     resonance {resonance} was {cents:.2} cents off"
                );
                assert!(
                    (0.05..0.2).contains(&peak),
                    "because the ladder's saturation sets the level: {cutoff_hz} Hz at \
                     {sample_rate} Hz, resonance {resonance} settled at {peak}"
                );
            }
        }
    }
}

#[test]
fn moog_stays_silent_until_a_sound_starts_its_oscillation() {
    let mut filter = MoogLadder::new(48_000.0);
    filter.set_cutoff(1_000.0);
    filter.set_resonance(1.0);
    assert!(
        (0..48_000).all(|_| filter.process(0.0) == 0.0),
        "because a silent patch must stay silent"
    );
}

/// Each stage passes `1 / sqrt(2)` at the cutoff and turns the signal by an
/// eighth of a cycle, so the four return a quarter of it upside down. Feedback
/// of `k` then gives `0.25 / (1 - k / 4)`.
#[test]
fn moog_level_at_the_cutoff_follows_its_resonance_at_any_cutoff() {
    // Quiet enough that the ladder does not saturate.
    const LEVEL: f64 = 1e-3;
    const SAMPLE_RATE_HZ: f64 = 48_000.0;
    for cutoff_hz in [400.0, 2_000.0, 12_000.0] {
        for (resonance, expected_db) in [(0.0, -12.04), (0.5, -5.58), (0.9, 13.15)] {
            let mut filter = MoogLadder::new(SAMPLE_RATE_HZ);
            filter.set_cutoff(cutoff_hz);
            filter.set_resonance(resonance);
            let response: Vec<f32> = (0..1 << 16)
                .map(|frame| {
                    filter.process(if frame == 0 { LEVEL as f32 } else { 0.0 }) / LEVEL as f32
                })
                .collect();
            let level = tone_level_db(&response, cutoff_hz, SAMPLE_RATE_HZ);
            assert!(
                (level - expected_db).abs() < 0.05,
                "because resonance means the same at every cutoff: {cutoff_hz} Hz, \
                 resonance {resonance} gave {level:.2} dB, expected {expected_db}"
            );
        }
    }
}

/// A constant passes every stage unchanged, so the feedback of `k` leaves
/// `1 / (1 + k)` of it, and compensation of `c` raises that to
/// `(1 + c * k) / (1 + k)`.
#[test]
fn moog_bass_compensation_gives_back_the_bass_that_resonance_takes() {
    const LEVEL: f64 = 1e-3;
    for (resonance, compensation, expected_db) in [
        (0.0, 0.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.5, 0.0, -9.83),
        (0.5, 1.0, 0.0),
        (0.9, 0.0, -13.59),
        (0.9, 0.5, -4.37),
        (0.9, 1.0, 0.0),
    ] {
        let mut filter = MoogLadder::new(48_000.0);
        filter.set_cutoff(2_000.0);
        filter.set_bass_compensation(compensation);
        filter.set_resonance(resonance);
        let settled = (0..48_000).fold(0.0, |_, _| filter.process(LEVEL as f32));
        let level = 20.0 * (f64::from(settled) / LEVEL).log10();
        assert!(
            (level - expected_db).abs() < 0.05,
            "because compensation returns its share of the bass: resonance {resonance}, \
             compensation {compensation} gave {level:.2} dB, expected {expected_db}"
        );
    }
}

/// Without resonance a constant leaves the ladder as `tanh(input * drive)`.
#[test]
fn moog_drive_pushes_the_sound_into_its_saturation() {
    for (input, drive, expected) in [
        (0.1, 0.0, 0.099_668),
        (0.1, 0.5, 0.378_328),
        (-0.1, 1.0, -0.919_363),
        (0.001, 1.0, 0.015_848),
    ] {
        let mut filter = MoogLadder::new(48_000.0);
        filter.set_cutoff(2_000.0);
        filter.set_drive(drive);
        let settled = (0..48_000).fold(0.0, |_, _| filter.process(input));
        assert!(
            (settled - expected).abs() < 1e-5,
            "because drive raises the input by up to 24 dB before it saturates: \
             {input} at drive {drive} gave {settled}, expected {expected}"
        );
    }
}

/// A cutoff that falls from the top of its range in one step releases no stored
/// sound: what the stages hold means the same at the new cutoff.
#[test]
fn moog_does_not_burst_when_its_cutoff_falls() {
    const SAMPLE_RATE_HZ: f64 = 48_000.0;
    const FRAMES: usize = 9_600;
    for resonance in [0.0, 0.9, 1.0] {
        for input_level in [0.0, 1.0] {
            for low_cutoff in [0.0, 0.1, 0.3, 0.5] {
                let mut filter = MoogLadder::new(SAMPLE_RATE_HZ);
                filter.set_resonance_control(resonance);
                filter.set_cutoff_control(1.2, SAMPLE_RATE_HZ);
                filter.process(1.0);
                let peak_of = |filter: &mut MoogLadder, start: usize| {
                    (start..start + FRAMES)
                        .map(|frame| {
                            let saw = (frame % 437) as f32 / 218.5 - 1.0;
                            filter.process(input_level * saw).abs()
                        })
                        .fold(0.0_f32, f32::max)
                };
                let before = peak_of(&mut filter, 0);
                filter.set_cutoff_control(low_cutoff, SAMPLE_RATE_HZ);
                let falling = peak_of(&mut filter, FRAMES);
                let settled = peak_of(&mut filter, 2 * FRAMES);
                assert!(
                    falling < 1.5 * before.max(settled) + 0.01,
                    "because a falling cutoff releases nothing: resonance {resonance}, input \
                     {input_level}, cutoff to {low_cutoff} peaked at {falling}, from {before} to {settled}"
                );
            }
        }
    }
}

#[test]
fn moog_plays_the_top_of_its_range_at_049_of_the_sample_rate() {
    const SAMPLE_RATE_HZ: f64 = 48_000.0;
    let mut filter = MoogLadder::new(SAMPLE_RATE_HZ);
    filter.set_cutoff_control(1.2, SAMPLE_RATE_HZ);
    filter.set_resonance(1.0);
    let rendered = impulse_response(&mut filter, SAMPLE_RATE_HZ as usize);
    let (hz, _) = settled_oscillation(&rendered, SAMPLE_RATE_HZ);
    assert!(
        (hz - 23_520.0).abs() < 2.0,
        "because the cutoff stops at 0.49 of the sample rate, got {hz:.1} Hz"
    );
}

/// The ladder's equation, solved by halving an interval 60 times and with its
/// stages written as the bilinear one-pole recurrence.
struct SolvedLadder {
    previous: [f64; 5],
    warped: f64,
    feedback: f64,
}

impl SolvedLadder {
    fn stages(&self, drive: f64) -> [f64; 5] {
        let mut next = [drive.tanh(), 0.0, 0.0, 0.0, 0.0];
        for stage in 0..4 {
            next[stage + 1] = (self.warped * (next[stage] + self.previous[stage])
                + (1.0 - self.warped) * self.previous[stage + 1])
                / (1.0 + self.warped);
        }
        next
    }

    fn process(&mut self, input: f64) -> f64 {
        let (mut low, mut high) = (-1_000.0, 1_000.0);
        for _ in 0..60 {
            let drive = (low + high) / 2.0;
            if drive + self.feedback * self.stages(drive)[4] < input {
                low = drive;
            } else {
                high = drive;
            }
        }
        self.previous = self.stages((low + high) / 2.0);
        self.previous[4]
    }
}

#[test]
fn moog_solves_its_feedback_for_loud_sounds() {
    const SAMPLE_RATE_HZ: f64 = 48_000.0;
    const FEEDBACK: f64 = 0.9 * 4.2;
    for (bass_compensation, drive, input_gain) in [
        (0.0, 0.0, 1.0),
        (1.0, 0.0, 1.0 + FEEDBACK),
        (1.0, 1.0, (1.0 + FEEDBACK) * 10.0_f64.powf(1.2)),
    ] {
        for cutoff_hz in [1_000.0, 8_000.0, 20_000.0] {
            let mut filter = MoogLadder::new(SAMPLE_RATE_HZ);
            filter.set_cutoff(cutoff_hz);
            filter.set_resonance(0.9);
            filter.set_bass_compensation(bass_compensation);
            filter.set_drive(drive);
            let mut reference = SolvedLadder {
                previous: [0.0; 5],
                warped: (std::f64::consts::PI * cutoff_hz / SAMPLE_RATE_HZ).tan(),
                feedback: FEEDBACK,
            };
            let mut error = 0.0_f64;
            for frame in 0..4_800 {
                let input = if frame % 100 < 50 { 2.0 } else { -2.0 };
                let output = f64::from(filter.process(input));
                let expected = reference.process(f64::from(input) * input_gain);
                error = error.max((output - expected).abs());
            }
            assert!(
                error < 1e-3,
                "because the feedback is solved within the sample: {cutoff_hz} Hz with bass \
                 compensation {bass_compensation} and drive {drive} was {error} off"
            );
        }
    }
}

/// For an input four times full scale, the worst peak found in a wide search was
/// 6.1. Settings that only switch between their extremes on every sample, which
/// this test does not try, reached 9.1. The limit leaves room above the first:
/// it guards against a runaway and is not a proven bound.
#[test]
fn moog_stays_bounded_while_its_settings_jump() {
    const FRAMES_PER_SEED: usize = 20_000;
    for seed in 1..=16_u64 {
        for (square_input, tuned) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut state = seed;
            let mut random = || {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 40) as f32 / (1_u64 << 24) as f32
            };
            let mut filter = MoogLadder::new(48_000.0);
            for _ in 0..FRAMES_PER_SEED {
                filter.set_cutoff_control(random() * 1.2, 48_000.0);
                filter.set_resonance_control(random());
                if tuned {
                    filter.set_bass_compensation(random());
                    filter.set_drive(random());
                }
                let noise = random() * 8.0 - 4.0;
                let input = if square_input {
                    4.0_f32.copysign(noise)
                } else {
                    noise
                };
                let output = filter.process(input);
                assert!(
                    output.abs() < 8.0,
                    "because jumping settings must not make the filter run away: seed {seed}, \
                     square input {square_input}, tuned {tuned}, got {output}"
                );
            }
        }
    }
}

/// At resonances below self-oscillation, whatever the cutoff.
#[test]
fn moog_does_not_ring_near_the_nyquist_frequency() {
    const SETTLE_FRAMES: usize = 6_000;
    const MEASURED_FRAMES: usize = 256;

    for sample_rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0] {
        for resonance in [0.0, 0.3, 0.5, 0.65, 0.9] {
            for step in 0..=120 {
                let control = step as f32 / 100.0;
                let mut filter = MoogLadder::new(sample_rate);
                filter.set_cutoff_control(control, sample_rate);
                filter.set_resonance_control(resonance);
                filter.process(1.0);
                for _ in 0..SETTLE_FRAMES {
                    filter.process(0.0);
                }
                // Demodulate the Nyquist frequency; differencing neighbours
                // first suppresses any wanted low oscillation.
                let mut previous = filter.process(0.0);
                let mut alternating = 0.0f32;
                for frame in 0..MEASURED_FRAMES {
                    let output = filter.process(0.0);
                    let sign = if frame % 2 == 0 { 1.0 } else { -1.0 };
                    alternating += sign * (output - previous) / 2.0;
                    previous = output;
                }
                let level = alternating.abs() / MEASURED_FRAMES as f32;
                assert!(
                    level < 1e-3,
                    "because the filter must fall silent: {sample_rate} Hz, cutoff {control}, resonance {resonance} rings at {level}"
                );
            }
        }
    }
}

/// The level in decibels of one frequency in an impulse response, measured by
/// a single-frequency Fourier sum so the frequency need not sit on an FFT bin.
fn tone_level_db(impulse_response: &[f32], hz: f64, sample_rate: f64) -> f64 {
    let (re, im) = impulse_response.iter().enumerate().fold(
        (0.0_f64, 0.0_f64),
        |(re, im), (frame, sample)| {
            let phase = std::f64::consts::TAU * hz / sample_rate * frame as f64;
            (
                re + *sample as f64 * phase.cos(),
                im - *sample as f64 * phase.sin(),
            )
        },
    );
    20.0 * re.hypot(im).log10()
}

fn impulse_response(filter: &mut impl FilterAlgorithm, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|frame| filter.process(if frame == 0 { 1.0 } else { 0.0 }))
        .collect()
}

/// A 96-sample comb at 48 kHz delays by 2 ms, so its comb frequency is 500 Hz.
const TWO_MS_COMB_DELAY_SAMPLES: f64 = 96.0;
const TWO_MS_COMB_GAIN: f64 = 0.7;
const COMB_LEVEL_TOLERANCE_DB: f64 = 0.01;

#[test]
fn comb_feedforward_produces_notches() {
    let mut filter = CombFilter::new(
        COMB_TEST_RATE_HZ,
        TWO_MS_COMB_DELAY_SAMPLES,
        TWO_MS_COMB_GAIN,
        CombType::Feedforward,
    );
    let response = impulse_response(&mut filter, 8192);

    for (hz, expected_db, reason) in [
        (
            500.0,
            4.609,
            "because the delayed copy arrives in phase and adds: 1 + 0.7",
        ),
        (1000.0, 4.609, "because every multiple of 500 Hz is a peak"),
        (
            250.0,
            -10.458,
            "because the delayed copy arrives inverted: 1 - 0.7",
        ),
        (
            750.0,
            -10.458,
            "because notches sit midway between the peaks",
        ),
    ] {
        let level = tone_level_db(&response, hz, COMB_TEST_RATE_HZ);
        assert!(
            (level - expected_db).abs() < COMB_LEVEL_TOLERANCE_DB,
            "{hz} Hz is {level:.3} dB, expected {expected_db} dB, {reason}"
        );
    }
}

#[test]
fn comb_feedback_produces_peaks() {
    let mut filter = CombFilter::new(
        COMB_TEST_RATE_HZ,
        TWO_MS_COMB_DELAY_SAMPLES,
        TWO_MS_COMB_GAIN,
        CombType::Feedback,
    );
    let response = impulse_response(&mut filter, 8192);

    for (hz, expected_db, reason) in [
        (
            500.0,
            10.458,
            "because each pass returns in phase: 1 / (1 - 0.7)",
        ),
        (1000.0, 10.458, "because every multiple of 500 Hz is a peak"),
        (
            250.0,
            -4.609,
            "because each pass returns inverted: 1 / (1 + 0.7)",
        ),
        (
            750.0,
            -4.609,
            "because troughs sit midway between the peaks",
        ),
    ] {
        let level = tone_level_db(&response, hz, COMB_TEST_RATE_HZ);
        assert!(
            (level - expected_db).abs() < COMB_LEVEL_TOLERANCE_DB,
            "{hz} Hz is {level:.3} dB, expected {expected_db} dB, {reason}"
        );
    }
}

#[test]
fn comb_gain_stability() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 100.0, 0.99, CombType::Feedback);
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
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 100.0, 0.0, CombType::Feedback);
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

/// The level a feedback comb at the highest gain `g` settles at for a constant
/// input of 1, and the most it can hold per unit of input: `1 / (1 - g)`.
const COMB_LOUDEST_LEVEL: f32 = (1.0 / (1.0 - CombFilter::MAX_GAIN)) as f32;

const COMB_TEST_RATE_HZ: f64 = 48_000.0;

#[test]
fn comb_cutoff_follows_the_shared_frequency_curve_and_raises_pitch() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 100.0, 0.5, CombType::Feedback);

    for (control, expected_delay, reason) in [
        (2.0 / 3.0, 24.0, "because 2/3 on the shared curve is 2 kHz"),
        (0.0, 2400.0, "because the lowest cutoff is 20 Hz"),
        (1.0, 2.4, "because the highest cutoff is 20 kHz"),
    ] {
        filter.set_cutoff_control(control, COMB_TEST_RATE_HZ);
        assert!(
            (filter.delay_samples() - expected_delay).abs() < 1e-5,
            "{reason}, got {}",
            filter.delay_samples()
        );
    }
}

/// Records the frequency an algorithm is asked for.
struct CutoffProbe(f64);

impl FilterAlgorithm for CutoffProbe {
    fn process(&mut self, input: f32) -> f32 {
        input
    }
    fn reset(&mut self) {}
    fn set_cutoff(&mut self, hz: f64, _sample_rate: f64) {
        self.0 = hz;
    }
}

#[test]
fn cutoff_control_spans_the_audible_range_evenly_in_pitch() {
    let mut probe = CutoffProbe(0.0);
    for (control, expected_hz) in [
        (0.0, 20.0),
        (1.0 / 3.0, 200.0),
        (2.0 / 3.0, 2_000.0),
        (1.0, 20_000.0),
    ] {
        probe.set_cutoff_control(control, COMB_TEST_RATE_HZ);
        assert!(
            (probe.0 / expected_hz - 1.0).abs() < 1e-6,
            "because each third of the control is a decade: {control} gave {} Hz, expected {expected_hz}",
            probe.0
        );
    }
}

#[test]
fn comb_impulse_returns_after_exactly_its_delay() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 4.0, 0.5, CombType::Feedback);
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
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 2.0, 0.5, CombType::Feedforward);

    let output = [1.0, -0.5, 0.0, 0.0, 0.0].map(|sample| filter.process(sample));

    assert_eq!(
        output,
        [1.0, -0.5, 0.5, -0.25, 0.0],
        "because each input passes at once and returns once, halved, two frames later"
    );
}

#[test]
fn comb_lengthened_mid_stream_keeps_its_held_samples_in_order() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 2.0, 0.0, CombType::Feedback);
    let mut output: Vec<f32> = [1.0, -0.5].map(|input| filter.process(input)).to_vec();
    filter.set_delay(4.0);
    output.extend([0.0; 4].map(|input| filter.process(input)));

    assert_eq!(
        output,
        [0.0, 0.0, 0.0, 0.0, 1.0, -0.5],
        "because each held sample leaves exactly four frames after it entered"
    );
}

#[test]
fn comb_shortened_mid_stream_plays_the_most_recent_samples() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 4.0, 0.0, CombType::Feedback);
    let mut output: Vec<f32> = [1.0, -0.5, 0.25, 0.75]
        .map(|input| filter.process(input))
        .to_vec();
    filter.set_delay(2.0);
    output.extend([0.0; 2].map(|input| filter.process(input)));

    assert_eq!(
        output,
        [0.0, 0.0, 0.0, 0.0, 0.25, 0.75],
        "because a 2-sample tap reads the two newest held samples, in order"
    );
}

#[test]
fn comb_never_allocates_across_its_cutoff_range() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 2.0, 0.5, CombType::Feedback);

    let allocations = crate::test_allocator::count_current_thread_allocations(|| {
        for control in [1.0, 0.0, 0.5, -3.0, 9.0, f32::NAN] {
            filter.set_cutoff_control(control, COMB_TEST_RATE_HZ);
            filter.process(1.0);
        }
        filter.set_delay(f64::INFINITY);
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
        2400.0,
        "because the longest delay is one period of {} Hz",
        MIN_CUTOFF_HZ
    );
}

#[test]
fn comb_keeps_a_delay_between_whole_samples() {
    let sample_rate = 44_000.0;
    let mut filter = CombFilter::new(sample_rate, 100.0, 0.5, CombType::Feedback);

    filter.set_cutoff_control(1.0, sample_rate);

    assert_eq!(
        filter.delay_samples(),
        2.2,
        "because one period of 20 kHz at 44 kHz is 2.2 samples"
    );
}

#[test]
fn comb_half_sample_delay_splits_an_impulse_over_two_frames() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 5.5, 0.0, CombType::Feedback);

    let output = impulse_response(&mut filter, 9);

    assert_eq!(
        output,
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0],
        "because 5.5 samples lies halfway between frame 5 and frame 6"
    );
}

#[test]
fn comb_quarter_sample_delay_weighs_the_nearer_frame_more() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 1.25, 0.0, CombType::Feedback);

    let output = impulse_response(&mut filter, 5);

    assert_eq!(
        output,
        [0.0, 0.75, 0.25, 0.0, 0.0],
        "because 1.25 samples lies a quarter of the way from frame 1 to frame 2"
    );
}

#[test]
fn comb_between_whole_samples_plays_in_tune() {
    let sample_rate = 44_100.0;
    let comb_hz = 3_000.0;
    let nearest_whole_sample_hz = 2_940.0;
    let mut filter = CombFilter::new(
        sample_rate,
        sample_rate / comb_hz,
        CombFilter::MAX_GAIN,
        CombType::Feedback,
    );

    let response = impulse_response(&mut filter, 1 << 16);

    let in_tune = tone_level_db(&response, comb_hz, sample_rate);
    let detuned = tone_level_db(&response, nearest_whole_sample_hz, sample_rate);
    assert!(
        (in_tune - 30.61).abs() < 0.5,
        "because a 14.7-sample comb at full resonance peaks at 3 kHz, got {in_tune:.2} dB"
    );
    assert!(
        in_tune > detuned + 10.0,
        "because 2940 Hz, the pitch of a 15-sample delay, is off the peak: \
         {in_tune:.2} dB at 3 kHz, {detuned:.2} dB at 2940 Hz"
    );
}

#[test]
fn comb_between_whole_samples_never_exceeds_its_whole_sample_level() {
    for delay_samples in [1.5, 1.999, 2.0001, 2.5, 5.25, 5.5, 17.9] {
        for alternate in [false, true] {
            let mut filter = CombFilter::new(
                COMB_TEST_RATE_HZ,
                delay_samples,
                CombFilter::MAX_GAIN,
                CombType::Feedback,
            );
            let loudest = (0..20_000)
                .map(|frame| {
                    let input = if alternate && frame % 2 == 1 {
                        -1.0
                    } else {
                        1.0
                    };
                    filter.process(input).abs()
                })
                .fold(0.0_f32, f32::max);

            assert!(
                loudest <= COMB_LOUDEST_LEVEL,
                "because interpolation must not add level at any frequency: \
                 delay {delay_samples}, alternating {alternate}, peak {loudest}"
            );
        }
    }
}

#[test]
fn comb_delay_that_is_not_a_number_becomes_the_shortest_delay() {
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 4.0, 0.0, CombType::Feedback);

    filter.set_delay(f64::NAN);
    let output = impulse_response(&mut filter, 3);

    assert_eq!(
        output,
        [0.0, 1.0, 0.0],
        "because the shortest delay returns the impulse one frame later"
    );
}

#[test]
fn comb_stays_bounded_while_its_cutoff_is_modulated_at_full_resonance() {
    // Each read is a weighted average, so the limit holds however the delay moves.
    let mut filter = CombFilter::new(COMB_TEST_RATE_HZ, 100.0, 0.0, CombType::Feedback);
    filter.set_resonance_control(1.0);

    let loudest = (0..20_000)
        .map(|frame| {
            filter.set_cutoff_control(if frame % 2 == 0 { 0.85 } else { 0.87 }, COMB_TEST_RATE_HZ);
            let input = match frame {
                0..2_000 if frame % 3 == 0 => 1.0,
                0..2_000 => -1.0,
                _ => 0.0,
            };
            filter.process(input).abs()
        })
        .fold(0.0_f32, f32::max);

    assert!(
        loudest <= COMB_LOUDEST_LEVEL,
        "because moving the delay every frame must not add energy to the loop, peak {loudest}"
    );
}

/// White noise at full scale.
fn full_scale_noise(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (f64::from(*state) / f64::from(u32::MAX) * 2.0 - 1.0) as f32
}

const NOISE_SEED: u32 = 0x2545_F491;

fn loudest(samples: impl Iterator<Item = f32>) -> f32 {
    samples.fold(0.0, |peak, sample| {
        if sample.is_finite() {
            peak.max(sample.abs())
        } else {
            f32::INFINITY
        }
    })
}

/// A filter that stores its past outputs can release more energy than it took
/// in when its cutoff jumps: this input drove one to infinity.
#[test]
fn a_biquad_stays_bounded_while_its_cutoff_jumps() {
    const SAMPLE_RATE_HZ: f64 = 44_100.0;
    const FRAMES: usize = 44_100;
    /// 200 jumps between the ends of the range each second.
    const HALF_PERIOD_FRAMES: usize = 110;
    /// A +24 dB peak reaches 141 over 200 noise seeds. The previous filter
    /// passed 600 in every case.
    const LOUDEST: f32 = 500.0;
    const SEEDS: u32 = 8;

    for mode in [
        BiquadMode::Lowpass,
        BiquadMode::Highpass,
        BiquadMode::Peaking,
    ] {
        for q in [0.1, 0.707, 10.0] {
            let level = loudest((0..SEEDS).map(|seed| {
                let mut filter = match mode {
                    BiquadMode::Lowpass => BiquadFilter::new_lowpass(0.1, q),
                    BiquadMode::Highpass => BiquadFilter::new_highpass(0.1, q),
                    BiquadMode::Peaking => BiquadFilter::new_peaking(0.1, q, 24.0),
                };
                let mut noise = NOISE_SEED.wrapping_add(seed);
                loudest((0..FRAMES).map(|frame| {
                    let open = (frame / HALF_PERIOD_FRAMES).is_multiple_of(2);
                    filter.set_cutoff_control(if open { 1.0 } else { 0.0 }, SAMPLE_RATE_HZ);
                    filter.process(full_scale_noise(&mut noise))
                }))
            }));

            assert!(
                level < LOUDEST,
                "because the filter stores levels, not outputs, {mode:?} at Q {q} \
                 stays bounded, got {level:e}"
            );
        }
    }
}

const RESONANCE_STEP_HZ: f64 = 100.0;

/// `(name, filter, highest static gain at a control resonance of 1)`, tuned to
/// `RESONANCE_STEP_HZ`. A Q of 10 raises the tuned frequency 10 times in the
/// pass modes, and a peak has its own gain at any Q.
fn resonant_biquads() -> [(&'static str, BiquadFilter, f32); 5] {
    const NORM: f64 = RESONANCE_STEP_HZ / COMB_TEST_RATE_HZ;
    [
        ("low-pass", BiquadFilter::new_lowpass(NORM, 1.0), 10.0),
        ("high-pass", BiquadFilter::new_highpass(NORM, 1.0), 10.0),
        (
            "-12 dB peak",
            BiquadFilter::new_peaking(NORM, 1.0, -12.0),
            1.0,
        ),
        ("+6 dB peak", BiquadFilter::new_peaking(NORM, 1.0, 6.0), 2.0),
        (
            "+24 dB peak",
            BiquadFilter::new_peaking(NORM, 1.0, 24.0),
            15.85,
        ),
    ]
}

/// A sine rings up at a high resonance. When that resonance falls, at once or
/// gradually, at any phase, the ringing must not burst out.
#[test]
fn a_biquad_does_not_burst_when_its_resonance_falls() {
    const SETTLE_FRAMES: usize = 24_000;
    const TAIL_FRAMES: usize = 6_000;
    const PERIOD_FRAMES: usize = 480;
    /// The old ringing briefly overlaps the new response.
    const OVERLAP: f32 = 1.5;

    for phase in (0..PERIOD_FRAMES).step_by(PERIOD_FRAMES / 8) {
        for ramp_frames in [1, 960, 4_800] {
            for (from, to) in [(1.0_f32, 0.0_f32), (1.0, 0.1), (0.9, 0.3)] {
                for frequency_ratio in [0.0, 0.1, 1.0, 4.0] {
                    for (name, mut filter, highest_gain) in resonant_biquads() {
                        let step_frame = SETTLE_FRAMES + phase;
                        let mut render = |frames: std::ops::Range<usize>| {
                            loudest(frames.map(|frame| {
                                let progress =
                                    frame.saturating_sub(step_frame) as f32 / ramp_frames as f32;
                                filter
                                    .set_resonance_control(from + (to - from) * progress.min(1.0));
                                let angle = std::f64::consts::TAU
                                    * RESONANCE_STEP_HZ
                                    * frequency_ratio
                                    * frame as f64
                                    / COMB_TEST_RATE_HZ;
                                filter.process(angle.cos() as f32)
                            }))
                        };
                        render(0..step_frame);
                        let after = render(step_frame..step_frame + TAIL_FRAMES);

                        assert!(
                            after <= highest_gain * OVERLAP,
                            "because the ringing fades with the resonance: {name}, {from} to {to} \
                             over {ramp_frames} frames at phase {phase}, input at \
                             {frequency_ratio} times the cutoff, reached {after}"
                        );
                    }
                }
            }
        }
    }
}

/// The reference is the textbook low-pass, which stores its past outputs and so
/// keeps its ringing. Shedding it would cost 2 dB here.
#[test]
fn a_low_pass_keeps_its_resonance_while_it_is_modulated() {
    const SWEEP_HZ: f64 = 20.0;
    const FRAMES: usize = 192_000;
    let norm = RESONANCE_STEP_HZ / COMB_TEST_RATE_HZ;
    let (sin, cos) = (std::f64::consts::TAU * norm).sin_cos();
    let mut filter = BiquadFilter::new_lowpass(norm, 1.0);
    let ([mut x1, mut x2], [mut y1, mut y2]) = ([0.0; 2], [0.0; 2]);
    let (mut energy, mut textbook_energy) = (0.0, 0.0);

    for frame in 0..FRAMES {
        let turn = |hz: f64| (std::f64::consts::TAU * hz * frame as f64 / COMB_TEST_RATE_HZ).sin();
        let control = 0.5 + 0.5 * turn(SWEEP_HZ);
        let input = turn(RESONANCE_STEP_HZ);
        filter.set_resonance_control(control as f32);
        energy += f64::from(filter.process(input as f32)).powi(2);

        let alpha = sin / (2.0 * (0.1 + 9.9 * control));
        let y = ((1.0 - cos) * (input / 2.0 + x1 + x2 / 2.0) + 2.0 * cos * y1 - (1.0 - alpha) * y2)
            / (1.0 + alpha);
        [x2, x1, y2, y1] = [x1, input, y1, y];
        textbook_energy += y * y;
    }

    let level = (energy / textbook_energy).sqrt();
    assert!(
        (level - 1.0).abs() < 0.05,
        "because a low-pass sheds no ringing, got {level} times the textbook level"
    );
}

#[test]
fn a_reset_biquad_forgets_its_input() {
    let mut filter = BiquadFilter::new_highpass(RESONANCE_STEP_HZ / COMB_TEST_RATE_HZ, 1.0);
    filter.set_resonance_control(1.0);
    filter.process(1.0);
    filter.reset();
    filter.set_resonance_control(0.0);

    assert_eq!(
        filter.process(0.0),
        0.0,
        "because the ringing fades toward the last input, which a reset clears"
    );
}

/// A constant input leaves no ringing to fade, so a high-pass must not click.
#[test]
fn a_high_pass_stays_silent_on_a_constant_input_when_its_resonance_falls() {
    let mut filter = BiquadFilter::new_highpass(RESONANCE_STEP_HZ / COMB_TEST_RATE_HZ, 1.0);
    filter.set_resonance_control(1.0);
    for _ in 0..96_000 {
        filter.process(1.0);
    }

    filter.set_resonance_control(0.0);
    let click = loudest((0..4_800).map(|_| filter.process(1.0)));

    assert!(
        click < 1e-6,
        "because the constant was already filtered out, got {click:e}"
    );
}

#[test]
fn a_biquad_stays_bounded_while_every_setting_moves_at_random() {
    const FRAMES: usize = 480_000;
    /// About twice the highest gain a static setting has for a worst-case input.
    const LOUDEST: f32 = 50.0;

    for hold_frames in [1, 7, 110, 2_000] {
        for (name, mut filter, _) in resonant_biquads() {
            let mut noise = NOISE_SEED;
            let level = loudest((0..FRAMES).map(|frame| {
                if frame.is_multiple_of(hold_frames) {
                    let mut control = || full_scale_noise(&mut noise) * 0.5 + 0.5;
                    filter.set_cutoff_control(control(), COMB_TEST_RATE_HZ);
                    filter.set_resonance_control(control());
                    filter.set_gain_db(f64::from(control()) * 48.0 - 24.0);
                }
                filter.process(full_scale_noise(&mut noise))
            }));

            assert!(
                level < LOUDEST,
                "because what it stores is bounded by the input, {name} changed every {hold_frames} frames \
                 stays bounded, got {level:e}"
            );
        }
    }
}
