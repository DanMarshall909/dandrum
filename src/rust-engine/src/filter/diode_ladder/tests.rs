use std::f64::consts::TAU;

use super::DiodeLadder;
use crate::filter::{FilterAlgorithm, MoogLadder};

const RATE_HZ: f64 = 48_000.0;
/// Quiet enough that nothing saturates.
const QUIET: f64 = 1e-3;

fn tuned(cutoff_hz: f64, resonance: f64, rate_hz: f64) -> DiodeLadder {
    let mut filter = DiodeLadder::new(rate_hz);
    filter.set_cutoff(cutoff_hz, rate_hz);
    filter.set_resonance(resonance);
    filter
}

/// How much louder a quiet sine at `hz` comes out, in dB.
fn response(filter: &mut dyn FilterAlgorithm, hz: f64) -> f64 {
    let (mut sine, mut cosine) = (0.0, 0.0);
    for frame in 0..96_000 {
        let angle = TAU * hz * f64::from(frame) / RATE_HZ;
        let output = f64::from(filter.process((QUIET * angle.sin()) as f32));
        if frame >= 48_000 {
            sine += output * angle.sin();
            cosine += output * angle.cos();
        }
    }
    20.0 * (f64::hypot(sine, cosine) / 24_000.0 / QUIET).log10()
}

/// `1 / (s^4 + 7s^3 + 15s^2 + 10s + 1)`, where the cutoff is at `s = j sqrt(10/7)`.
#[test]
fn the_slope_starts_early_and_steepens_gradually() {
    for (hz, expected) in [
        (100.0, -3.04),
        (300.0, -10.59),
        (1_000.0, -25.29),
        (4_000.0, -58.03),
    ] {
        let level = response(&mut tuned(1_000.0, 0.0, RATE_HZ), hz);
        assert!(
            (level - expected).abs() < 0.05,
            "because four coupled stages let {hz} Hz through at {expected} dB, not {level}"
        );
    }
}

/// The levels of the harmonics of a TB-303's saw, less the level of the first,
/// 30 to 120 ms into the unaccented saw at 50 % cutoff in the DinSync set A1.
#[test]
fn a_dark_note_falls_off_as_a_recorded_tb_303_does() {
    const PITCH_HZ: f64 = 65.27;
    const RECORDED: [f64; 12] = [
        0.0, -7.9, -14.5, -19.9, -24.6, -28.8, -32.6, -36.1, -39.4, -42.5, -45.5, -48.2,
    ];
    let worst = |make: &dyn Fn() -> Box<dyn FilterAlgorithm>, low_cut_hz: f64| {
        let levels: Vec<f64> = (1..=RECORDED.len())
            .map(|harmonic| {
                let hz = PITCH_HZ * harmonic as f64;
                // The circuit around the filter also cuts the lows.
                let low_cut = hz / hz.hypot(low_cut_hz);
                response(&mut *make(), hz) + 20.0 * (low_cut / harmonic as f64).log10()
            })
            .collect();
        levels
            .iter()
            .zip(RECORDED)
            .map(|(level, recorded)| (level - levels[0] - recorded).abs())
            .fold(0.0, f64::max)
    };
    let diode = worst(&|| Box::new(tuned(394.4, 0.0, RATE_HZ)), 120.0);
    assert!(
        diode < 0.2,
        "because this is the filter that the note was played through: {diode} dB off"
    );
    let moog = worst(
        &|| {
            let mut filter = MoogLadder::new(RATE_HZ);
            filter.set_cutoff(372.1);
            Box::new(filter)
        },
        20.0,
    );
    assert!(
        moog > 1.5,
        "because even the best settings of a Moog ladder miss it: {moog} dB off"
    );
}

#[test]
fn it_rings_at_its_cutoff_and_sustains_only_near_full_resonance() {
    for rate_hz in [44_100.0, 96_000.0] {
        // Lower down, the low cut in the loop keeps it from sustaining itself.
        for cutoff_hz in [4_000.0, 8_000.0] {
            let ring = |resonance: f64| {
                let mut filter = tuned(cutoff_hz, resonance, rate_hz);
                filter.process(1.0);
                (0..rate_hz as usize)
                    .map(|_| filter.process(0.0))
                    .collect::<Vec<_>>()
            };
            let peak =
                |samples: &[f32]| samples.iter().fold(0.0, |peak, x| f32::max(peak, x.abs()));
            let steady = ring(1.0);
            let late = &steady[steady.len() / 2..];
            let cycles = late
                .windows(2)
                .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
                .count();
            let pitch = cycles as f64 * 2.0;
            assert!(
                (pitch / cutoff_hz - 1.0).abs() < 0.015,
                "because a cutoff of {cutoff_hz} Hz must sound there at {rate_hz} Hz, not at {pitch}"
            );
            assert!(peak(late) > 1e-3, "because full resonance sustains itself");
            let ending = ring(0.9);
            assert!(
                peak(&ending[ending.len() / 2..]) < 1e-6,
                "because anything less than near full resonance dies away"
            );
        }
    }
}

/// The gain of the circuit in dB: `1 / (s^4 + 7s^3 + 15s^2 + 10s + 1)` in a loop
/// with a low cut of 43 Hz, and 0.165 of the feedback added to the input.
fn circuit_response(cutoff_hz: f64, feedback: f64, hz: f64) -> f64 {
    let times = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let w = hz / cutoff_hz * (10.0_f64 / 7.0).sqrt();
    let ladder = (w.powi(4) - 15.0 * w * w + 1.0, 10.0 * w - 7.0 * w.powi(3));
    let ratio = hz / 43.0;
    let low_cut = (
        ratio * ratio / (1.0 + ratio * ratio),
        ratio / (1.0 + ratio * ratio),
    );
    let looped = times((feedback, 0.0), low_cut);
    let below = (ladder.0 + looped.0, ladder.1 + looped.1);
    20.0 * ((1.0 + 0.165 * feedback) / below.0.hypot(below.1)).log10()
}

#[test]
fn resonance_follows_the_circuit_down_to_the_bass() {
    let full = 1.05 * (150.0 / 7.0 - 100.0 / 49.0 - 1.0);
    for resonance in [0.25, 0.5, 0.65] {
        for hz in [30.0, 65.0, 130.0, 500.0, 950.0] {
            let expected = circuit_response(1_000.0, resonance * full, hz);
            let level = response(&mut tuned(1_000.0, resonance, RATE_HZ), hz);
            assert!(
                (level - expected).abs() < 0.1,
                "because the TB-303 cuts the lows of its feedback, a resonance of {resonance} \
                 should give {expected:.2} dB at {hz} Hz, not {level:.2}"
            );
        }
    }
}

/// The feedback loop is exact when the ladder's input is
/// `tanh(input - feedback * low_cut(output))` on every sample.
#[test]
fn a_loud_sound_keeps_the_loop_balanced() {
    let feedback = 0.9 * 1.05 * (150.0 / 7.0 - 100.0 / 49.0 - 1.0);
    let slope = (std::f64::consts::PI * 43.0 / RATE_HZ).tan();
    for level in [0.5_f64, 5.0, 100.0] {
        let mut filter = tuned(1_000.0, 0.9, RATE_HZ);
        let mut lows = 0.0;
        for frame in 0..4_800 {
            let input = (level * (TAU * 300.0 * f64::from(frame) / RATE_HZ).sin()) as f32;
            filter.process(input);
            let output = filter.levels[3];
            let moved = (output - lows) * slope / (1.0 + slope);
            let cut = output - lows - moved;
            lows += 2.0 * moved;
            let balance = (f64::from(input) * (1.0 + 0.165 * feedback) - feedback * cut).tanh();
            assert!(
                (filter.driven - balance).abs() < 1e-6,
                "because an unsolved loop is out of tune when loud: {}, not {balance}, at frame \
                 {frame} of level {level}",
                filter.driven
            );
        }
    }
}

#[test]
fn it_stays_bounded_while_its_settings_jump() {
    let mut filter = tuned(20.0, 1.0, 44_100.0);
    let mut random = 1_u32;
    for frame in 0..200_000 {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        if frame % 7 == 0 {
            filter.set_cutoff_control((random >> 16) as f32 / 65_535.0 * 1.2, 44_100.0);
            filter.set_resonance(f64::from(random & 0xff) / 255.0);
        }
        let output = filter.process(if random & 0x100 == 0 { 100.0 } else { -100.0 });
        assert!(
            output.abs() < 4.0,
            "because its input never passes 1, and sudden jumps overshoot only a little: {output} \
             at frame {frame}"
        );
    }
}

#[test]
fn reset_leaves_silence() {
    let mut filter = tuned(1_000.0, 1.0, RATE_HZ);
    for _ in 0..1_000 {
        filter.process(0.7);
    }
    filter.reset();
    assert_eq!(
        filter.process(0.0),
        0.0,
        "because a new voice starts without the last one's sound"
    );
}

#[test]
fn a_cutoff_of_nothing_lets_nothing_through() {
    let mut filter = tuned(0.0, 0.5, RATE_HZ);
    let output: Vec<f32> = (0..100).map(|_| filter.process(1.0)).collect();
    assert_eq!(
        output, [0.0; 100],
        "because a closed filter is silent, not broken"
    );
}

#[test]
fn a_tail_fades_to_exact_silence() {
    let mut filter = tuned(1_000.0, 0.5, RATE_HZ);
    filter.process(1.0);
    let tail = (0..192_000).map(|_| filter.process(0.0)).last();
    assert_eq!(tail, Some(0.0), "because the sound has long ended");
    assert_eq!(
        (filter.levels, filter.loop_lows),
        ([0.0; 4], 0.0),
        "because levels too small to hear would make every later sample slow"
    );
}
