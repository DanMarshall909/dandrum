use super::*;
use std::f64::consts::TAU;

const SAMPLE_RATE_HZ: f32 = 48_000.0;
/// The note of the recordings.
const LOW_C_HZ: f32 = 65.64;

fn play(wave: CircuitWave, frequency: f32, seconds: f32) -> Vec<f32> {
    let mut oscillator = CircuitOscillator::new(wave, SAMPLE_RATE_HZ);
    let mut phase = 0.0;
    (0..(seconds * SAMPLE_RATE_HZ) as usize)
        .map(|_| oscillator.next(&mut phase, frequency))
        .collect()
}

/// The level of one frequency in dB, through a Hann window over all of `sound`.
fn level(sound: &[f32], hz: f64) -> f64 {
    let (mut real, mut imaginary) = (0.0, 0.0);
    for (index, &x) in sound.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * index as f64 / sound.len() as f64).cos();
        let angle = TAU * hz * index as f64 / f64::from(SAMPLE_RATE_HZ);
        real += f64::from(x) * window * angle.cos();
        imaginary += f64::from(x) * window * angle.sin();
    }
    20.0 * (real.hypot(imaginary) * 4.0 / sound.len() as f64)
        .max(1e-12)
        .log10()
}

/// The share of each cycle that the settled square spends on its flat side.
fn width(frequency: f32) -> f64 {
    let sound = play(CircuitWave::Square, frequency, 1.0);
    let settled = &sound[sound.len() / 2..];
    let (low, high) = settled
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), &x| {
            (low.min(x), high.max(x))
        });
    let above = settled.iter().filter(|&&x| x > (low + high) / 2.0).count();
    above as f64 / settled.len() as f64
}

#[test]
fn circuit_square_differs_from_the_saw_as_in_a_recorded_tb303() {
    /// Square minus saw in dB, harmonic by harmonic. The filter's own effect
    /// cancels. Medians over 40 pairs of notes; they agree within 0.7 dB.
    const RECORDED: [f64; 12] = [
        0.4, -10.2, 0.2, -6.5, -0.6, -3.9, -2.1, -2.2, -4.3, -1.2, -7.8, -0.7,
    ];
    let [saw, square] = [CircuitWave::Saw, CircuitWave::Square]
        .map(|wave| play(wave, LOW_C_HZ, 1.0).split_off(SAMPLE_RATE_HZ as usize / 2));
    let ours: [f64; 12] = std::array::from_fn(|index| {
        let hz = f64::from(LOW_C_HZ) * (index + 1) as f64;
        level(&square, hz) - level(&saw, hz)
    });
    // One gain for the whole square: the switch between the waves has none.
    let gain = ours[0] - RECORDED[0];
    assert!(
        gain.abs() < 1.0,
        "the square should be as loud as in the recordings, but is {gain:.2} dB off"
    );
    for (harmonic, (ours, theirs)) in ours.iter().zip(RECORDED).enumerate() {
        let difference = ours - gain - theirs;
        assert!(
            difference.abs() < 1.0,
            "harmonic {} should be within 1 dB of the recordings, but is {difference:.2} dB off",
            harmonic + 1
        );
    }
}

#[test]
fn circuit_square_narrows_as_the_pitch_rises() {
    // From the full circuit, solved with four sets of plausible voltages.
    for (hz, simulated) in [(32.7, 0.61), (65.4, 0.534), (130.8, 0.49), (261.6, 0.44)] {
        let ours = 1.0 - width(hz);
        assert!(
            (ours - simulated).abs() < 0.03,
            "at {hz} Hz the pulse should take {simulated} of a cycle, but takes {ours:.3}"
        );
    }
}

#[test]
fn circuit_waves_do_not_fold_harmonics_back_down() {
    const HIGH_HZ: f64 = 1_244.5;
    const AUDIBLE_HZ: f64 = 10_000.0;
    /// Far enough from a harmonic for the window to tell them apart.
    const CLEAR_HZ: f64 = 20.0;
    let rate = f64::from(SAMPLE_RATE_HZ);
    for wave in [CircuitWave::Saw, CircuitWave::Square] {
        let sound = play(wave, HIGH_HZ as f32, 0.5).split_off(SAMPLE_RATE_HZ as usize / 4);
        let note = level(&sound, HIGH_HZ);
        let mut checked = 0;
        for harmonic in 1..1_000 {
            let hz = f64::from(harmonic) * HIGH_HZ;
            let folded = (hz - (hz / rate).round() * rate).abs();
            let nearest = (folded / HIGH_HZ).round() * HIGH_HZ;
            if folded > AUDIBLE_HZ || (folded - nearest).abs() < CLEAR_HZ {
                continue;
            }
            checked += 1;
            let stray = level(&sound, folded) - note;
            assert!(
                stray < -60.0,
                "{wave:?} folds harmonic {harmonic} down to {folded:.0} Hz at {stray:.1} dB"
            );
        }
        assert!(
            checked > 100,
            "only {checked} folded harmonics were checked"
        );
    }
}

#[test]
fn circuit_waves_stay_bounded_at_any_pitch() {
    for wave in [CircuitWave::Saw, CircuitWave::Square] {
        for frequency in [
            0.0,
            -100.0,
            0.01,
            20.0,
            14_080.0,
            48_000.0,
            f32::MAX,
            f32::NAN,
        ] {
            let peak = play(wave, frequency, 0.25).iter().fold(0.0_f32, |peak, x| {
                assert!(x.is_finite(), "{wave:?} at {frequency} Hz should be finite");
                peak.max(x.abs())
            });
            assert!(
                peak < 1.7,
                "{wave:?} at {frequency} Hz should stay near full scale, but peaks at {peak}"
            );
        }
    }
}

#[test]
fn circuit_waves_survive_a_stop_at_the_end_of_a_cycle() {
    for wave in [CircuitWave::Saw, CircuitWave::Square] {
        let mut oscillator = CircuitOscillator::new(wave, SAMPLE_RATE_HZ);
        // A phase just below 1 rounds up to it when it is stored.
        let mut phase = 1.0;
        oscillator.next(&mut phase, 0.0);
        let sound: Vec<_> = (0..4_800)
            .map(|_| oscillator.next(&mut phase, 440.0))
            .collect();
        assert!(
            level(&sound, 440.0) > -12.0,
            "{wave:?} should sound again after a pitch of 0"
        );
    }
}

#[test]
fn circuit_oscillator_reset_starts_it_over() {
    for wave in [CircuitWave::Saw, CircuitWave::Square] {
        let mut oscillator = CircuitOscillator::new(wave, SAMPLE_RATE_HZ);
        let mut first_500 = || {
            let mut phase = 0.0;
            let sound: Vec<_> = (0..500)
                .map(|_| oscillator.next(&mut phase, LOW_C_HZ))
                .collect();
            oscillator.reset();
            sound
        };
        assert_eq!(
            first_500(),
            first_500(),
            "a reset {wave:?} should start over"
        );
    }
}
