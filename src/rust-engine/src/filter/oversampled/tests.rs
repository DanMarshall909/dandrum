use std::f64::consts::TAU;

use super::Oversampled;
use crate::filter::{
    AdjustedMoogLadder, FilterAdjustment, FilterAlgorithm, MoogLadder, SaturatePlace,
    SaturationShape,
};

const RATE_HZ: f64 = 48_000.0;
const INNER_RATE_HZ: f64 = 96_000.0;

/// Hands on its input, so that only the two conversions are heard.
struct Nothing;

impl FilterAlgorithm for Nothing {
    fn process(&mut self, input: f32) -> f32 {
        input
    }

    fn reset(&mut self) {}
}

fn sine(hz: f64, level: f64) -> impl Iterator<Item = f32> {
    (0..48_000).map(move |frame| (level * (TAU * hz * f64::from(frame) / RATE_HZ).sin()) as f32)
}

/// The level at `hz` of the last half second, in dB below full scale.
fn level_at(hz: f64, samples: &[f32]) -> f64 {
    let settled = &samples[24_000..];
    let (sine, cosine) =
        settled
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(sine, cosine), (frame, sample)| {
                let angle = TAU * hz * frame as f64 / RATE_HZ;
                (
                    sine + f64::from(*sample) * angle.sin(),
                    cosine + f64::from(*sample) * angle.cos(),
                )
            });
    20.0 * (2.0 * f64::hypot(sine, cosine) / settled.len() as f64).log10()
}

fn run(filter: &mut dyn FilterAlgorithm, input: impl Iterator<Item = f32>) -> Vec<f32> {
    input.map(|sample| filter.process(sample)).collect()
}

#[test]
fn the_conversions_keep_every_audible_level() {
    for hz in [20.0, 1_000.0, 10_000.0, 20_000.0] {
        let output = run(&mut Oversampled::new(Nothing), sine(hz, 1.0));
        let level = level_at(hz, &output);
        assert!(
            level.abs() < 0.001,
            "because only the filter may change the sound: {hz} Hz came out at {level} dB"
        );
    }
}

/// The fifth harmonic of 7 kHz is 35 kHz, which folds to 13 kHz at 48 kHz.
#[test]
fn harmonics_beyond_hearing_do_not_fold_back() {
    let clip = [FilterAdjustment::Saturate {
        name: "clip".to_string(),
        at: SaturatePlace::Input,
        shape: SaturationShape::Hard,
        amount: 1.0,
        bias: 0.0,
    }];
    let folded = |filter: &mut dyn FilterAlgorithm| {
        filter.set_cutoff(20_000.0, RATE_HZ);
        level_at(13_000.0, &run(filter, sine(7_000.0, 0.5)))
    };
    let plain = folded(&mut AdjustedMoogLadder::new(RATE_HZ, &clip));
    let oversampled = folded(&mut Oversampled::new(AdjustedMoogLadder::new(
        INNER_RATE_HZ,
        &clip,
    )));
    assert!(
        plain > -40.0 && oversampled < plain - 35.0,
        "because twice the rate has room for 35 kHz: {plain} dB without, {oversampled} dB with"
    );
}

/// Four equal poles pass `(1 + x^2)^-2`, where `x` is the ratio of the warped
/// frequencies `tan(pi f / rate)`. An analog filter is 20.5 dB down here.
#[test]
fn a_high_cutoff_keeps_more_of_its_analog_slope() {
    let level = |filter: &mut dyn FilterAlgorithm| {
        filter.set_cutoff(12_000.0, RATE_HZ);
        level_at(18_000.0, &run(filter, sine(18_000.0, 0.001))) + 60.0
    };
    let plain = level(&mut MoogLadder::new(RATE_HZ));
    let oversampled = level(&mut Oversampled::new(MoogLadder::new(INNER_RATE_HZ)));
    assert!(
        (plain + 33.4).abs() < 0.1,
        "because the plain rate bends the slope: {plain} dB"
    );
    assert!(
        (oversampled + 22.3).abs() < 0.1,
        "because twice the rate bends it less: {oversampled} dB"
    );
}

#[test]
fn a_tail_fades_to_exact_silence_and_reset_ends_it_at_once() {
    let mut filter = Oversampled::new(Nothing);
    run(&mut filter, sine(1_000.0, 1.0));
    let tail = run(&mut filter, std::iter::repeat_n(0.0, 48_000));
    assert_eq!(
        tail.last(),
        Some(&0.0),
        "because a tail that never ends costs time"
    );
    run(&mut filter, sine(1_000.0, 1.0));
    filter.reset();
    assert_eq!(
        filter.process(0.0),
        0.0,
        "because a new voice starts without the last one's sound"
    );
}

/// Between two such samples the conversion overshoots what an `f32` can hold.
#[test]
fn the_loudest_input_does_not_silence_the_filter_for_good() {
    let mut filter = Oversampled::new(MoogLadder::new(INNER_RATE_HZ));
    filter.set_cutoff(1_000.0, RATE_HZ);
    let loudest = (0..64).map(|frame| if frame % 8 < 4 { f32::MAX } else { f32::MIN });
    let output = run(&mut filter, loudest.chain(std::iter::repeat_n(0.0, 48_000)));
    assert!(
        output.iter().all(|sample| sample.is_finite()),
        "because one runaway moment must not leave a filter broken until it is reset"
    );
}
