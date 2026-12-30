//! `examples/patches/tb303.yaml`, played as a host plays it and compared with
//! levels measured from recordings of a TB-303 (docs/tb303.md).

use std::collections::BTreeMap;
use std::path::Path;

use crate::core::TimedInputEvent;
use crate::graph_processor::render_kernel_offline_named_with_inputs;
use crate::kernel::document::load_kernel_patch_file;
use crate::patch::RenderSettings;
use crate::preparation::{
    HostBuses, PreparationContext, prepare_kernel_patch_for_planar_host_with_context,
};
use crate::sample::PreparedSamplerAssets;
use crate::script::ScriptEvent;

const PATCH: &str = "../../examples/patches/tb303.yaml";
const OUTPUT: &str = "master";
const CUTOFF: &str = "cutoff";
const RESONANCE: &str = "resonance";
const ENV_MOD: &str = "env_mod";
const DECAY: &str = "decay";
const ACCENT: &str = "accent";
const WAVEFORM: &str = "waveform";
const TUNE: &str = "tune";
const SLIDE_MS: &str = "slide_ms";
const LEVEL: &str = "level";
const DRIFT: &str = "drift";
const NOISE: &str = "noise";
const VARIATION: &str = "variation";
const UNIT: &str = "unit";

const SAMPLE_RATE_HZ: u32 = 48_000;
const BLOCK_FRAMES: u32 = 64;
const SECOND: u64 = SAMPLE_RATE_HZ as u64;
/// The note of the recordings, 65.4 Hz.
const LOW_C: u8 = 36;
const LOW_C_HZ: f64 = 65.406;
const OCTAVE_UP: u8 = LOW_C + 12;
/// A harmonic only an open filter lets through.
const TOP_HZ: f64 = 40.0 * LOW_C_HZ;
/// How far notes overlap or stand apart: 10 ms.
const GAP: u64 = SECOND / 100;
const PLAIN: u8 = 99;
const ACCENTED: u8 = 100;
const HARMONICS: usize = 12;

type Knobs<'a> = &'a [(&'a str, f32)];
/// `(frame, note, velocity)`; velocity 0 ends the note.
type Notes<'a> = &'a [(u64, u8, u8)];

fn play(knobs: Knobs, notes: Notes, frames: u64) -> Vec<f32> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(PATCH);
    let patch = load_kernel_patch_file(&path).expect("the TB-303 patch should load");
    let settings = RenderSettings {
        sample_rate_hz: SAMPLE_RATE_HZ,
        block_size_frames: BLOCK_FRAMES,
        duration_frames: frames,
    };
    let mut buses = HostBuses::new().with_output(OUTPUT, 1);
    let mut inputs = BTreeMap::new();
    for &(name, value) in knobs {
        buses = buses.with_input(name, 1);
        inputs.insert(name.to_string(), vec![vec![value; frames as usize]]);
    }
    let prepared = prepare_kernel_patch_for_planar_host_with_context(
        &patch,
        &settings,
        &buses,
        &PreparationContext::new(path.parent().expect("a file has a folder"), SAMPLE_RATE_HZ),
    )
    .expect("the TB-303 patch should prepare for a host");
    let events = notes
        .iter()
        .map(|&(frame, note, velocity)| {
            let event = match velocity {
                0 => ScriptEvent::NoteOff { note },
                _ => ScriptEvent::NoteOn { note, velocity },
            };
            TimedInputEvent::new(frame, event)
        })
        .collect();
    let mut outputs = render_kernel_offline_named_with_inputs(
        &prepared,
        events,
        &PreparedSamplerAssets::empty(),
        &inputs,
    )
    .expect("the TB-303 patch should render");
    outputs.remove(0).1.remove(0)
}

fn held(knobs: Knobs, velocity: u8) -> Vec<f32> {
    play(knobs, &[(0, LOW_C, velocity)], SECOND)
}

fn rms(sound: &[f32]) -> f64 {
    let power: f64 = sound.iter().map(|&x| f64::from(x).powi(2)).sum();
    (power / sound.len() as f64).sqrt()
}

fn rms_at(sound: &[f32], ms: u64) -> f64 {
    let start = (ms * SECOND / 1000) as usize;
    rms(&sound[start..start + 1920])
}

fn decibels(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// The level of one frequency over the 93 ms from `ms`, through a Hann window.
fn level_at(sound: &[f32], ms: u64, hz: f64) -> f64 {
    const FRAMES: usize = 4464;
    let start = (ms * SECOND / 1000) as usize;
    let (mut real, mut imaginary) = (0.0, 0.0);
    for (index, &x) in sound[start..start + FRAMES].iter().enumerate() {
        let turn = std::f64::consts::TAU * index as f64;
        let windowed = f64::from(x) * (0.5 - 0.5 * (turn / FRAMES as f64).cos());
        let angle = turn * hz / f64::from(SAMPLE_RATE_HZ);
        real += windowed * angle.cos();
        imaginary += windowed * angle.sin();
    }
    decibels(real.hypot(imaginary))
}

fn harmonics(sound: &[f32], ms: u64) -> [f64; HARMONICS] {
    std::array::from_fn(|index| level_at(sound, ms, LOW_C_HZ * (index + 1) as f64))
}

/// The spread of `ours - theirs`, whatever the difference in overall level.
fn mismatch(ours: &[f64; HARMONICS], theirs: &[f64; HARMONICS]) -> f64 {
    let difference: [f64; HARMONICS] = std::array::from_fn(|index| ours[index] - theirs[index]);
    let mean = difference.iter().sum::<f64>() / HARMONICS as f64;
    let spread: f64 = difference.iter().map(|d| (d - mean).powi(2)).sum();
    (spread / HARMONICS as f64).sqrt()
}

struct Recorded {
    note: &'static str,
    /// Cutoff, resonance, envelope modulation, decay, accent and waveform, where
    /// the knobs of the hardware stood.
    knobs: [f32; 6],
    velocity: u8,
    /// The first harmonics in dB, 100 ms and 600 ms into the note.
    levels: [[f64; HARMONICS]; 2],
}

const RECORDED: [Recorded; 6] = [
    Recorded {
        note: "dark saw",
        knobs: [0.25, 0.0, 0.0, 0.0, 0.0, 0.0],
        velocity: PLAIN,
        levels: [
            [
                0.0, -9.9, -18.0, -24.9, -30.9, -36.1, -41.0, -45.3, -49.2, -53.0, -56.1, -59.7,
            ],
            [
                0.0, -10.2, -18.5, -25.5, -31.7, -37.1, -42.0, -46.6, -50.4, -54.0, -56.8, -59.0,
            ],
        ],
    },
    Recorded {
        note: "saw, knobs half way",
        knobs: [0.5, 0.5, 0.5, 0.5, 0.5, 0.0],
        velocity: PLAIN,
        levels: [
            [
                0.0, -2.4, -3.9, -4.9, -6.1, -8.8, -13.1, -17.6, -21.8, -25.4, -28.6, -31.4,
            ],
            [
                0.0, -1.9, -3.5, -7.7, -14.2, -20.2, -25.2, -29.4, -33.0, -36.3, -39.3, -42.3,
            ],
        ],
    },
    Recorded {
        note: "saw, full resonance",
        knobs: [0.5, 1.0, 0.5, 0.5, 0.5, 0.0],
        velocity: PLAIN,
        levels: [
            [
                0.0, -2.2, -3.7, -4.4, -4.2, -2.9, -0.1, 0.0, -7.7, -14.1, -18.7, -22.5,
            ],
            [
                -0.1, -1.7, -1.8, 0.0, -0.1, -9.2, -16.3, -21.7, -26.3, -30.0, -32.9, -35.9,
            ],
        ],
    },
    Recorded {
        note: "square, long decay",
        knobs: [0.5, 0.5, 0.5, 0.75, 0.5, 1.0],
        velocity: PLAIN,
        levels: [
            [
                0.0, -13.2, -4.6, -12.5, -7.4, -11.5, -11.2, -14.1, -19.4, -19.7, -29.5, -25.2,
            ],
            [
                0.0, -12.9, -3.6, -12.0, -9.4, -17.7, -20.6, -25.1, -31.0, -31.1, -41.0, -36.5,
            ],
        ],
    },
    Recorded {
        note: "accented saw",
        knobs: [0.5, 0.5, 0.5, 0.5, 0.75, 0.0],
        velocity: ACCENTED,
        levels: [
            [
                0.0, -2.3, -3.7, -5.7, -9.9, -15.3, -20.4, -24.8, -28.5, -31.8, -34.7, -37.4,
            ],
            [
                0.0, -2.0, -4.3, -9.7, -16.3, -22.2, -27.0, -31.2, -34.8, -38.0, -41.4, -44.3,
            ],
        ],
    },
    Recorded {
        note: "accented square, bright",
        knobs: [0.75, 0.75, 0.75, 1.0, 0.75, 1.0],
        velocity: ACCENTED,
        levels: [
            [
                0.0, -13.1, -4.4, -12.5, -7.3, -10.8, -8.5, -7.7, -8.7, -5.8, -14.3, -10.7,
            ],
            [
                0.0, -12.7, -3.3, -10.1, -2.9, -5.5, -8.4, -14.7, -21.6, -22.7, -33.0, -29.0,
            ],
        ],
    },
];

#[test]
fn tb303_notes_have_the_harmonics_of_a_recorded_one() {
    const LIMIT_DB: f64 = 2.0;
    for recorded in &RECORDED {
        let names = [CUTOFF, RESONANCE, ENV_MOD, DECAY, ACCENT, WAVEFORM];
        let knobs: Vec<_> = names.into_iter().zip(recorded.knobs).collect();
        let sound = held(&knobs, recorded.velocity);
        for (ms, theirs) in [100, 600].into_iter().zip(&recorded.levels) {
            let difference = mismatch(&harmonics(&sound, ms), theirs);
            assert!(
                difference < LIMIT_DB,
                "{} at {ms} ms should be within {LIMIT_DB} dB of the TB-303, but is {difference:.2} dB away",
                recorded.note
            );
        }
    }
}

/// How much louder an accent starts at each position of its knob. In the
/// recordings: nothing at a quarter, then 1.3, 3.3 and 5 dB over 90 ms.
#[test]
fn tb303_small_accents_add_no_loudness() {
    let louder = |accent| {
        let level = |velocity| {
            let knobs = [
                (CUTOFF, 1.0),
                (RESONANCE, 0.0),
                (ENV_MOD, 0.0),
                (ACCENT, accent),
            ];
            level_at(&held(&knobs, velocity), 20, LOW_C_HZ)
        };
        level(ACCENTED) - level(PLAIN)
    };
    for (accent, recorded, limit) in [
        (0.25, 0.0, 0.2),
        (0.5, 1.3, 1.0),
        (0.75, 3.3, 1.0),
        (1.0, 4.8, 1.0),
    ] {
        let ours = louder(accent);
        assert!(
            (ours - recorded).abs() < limit,
            "with the accent knob at {accent} an accent should add about {recorded} dB, but adds {ours:.2}"
        );
    }
}

#[test]
fn tb303_imperfections_are_off_at_0() {
    let clean = held(&[], PLAIN);
    for unit in [2.0, 16.0] {
        assert_eq!(
            clean,
            held(&[(UNIT, unit)], PLAIN),
            "without variation every unit should sound the same"
        );
    }
    assert_eq!(
        clean,
        held(&[(DRIFT, 0.0), (NOISE, 0.0), (VARIATION, 0.0)], PLAIN),
        "the imperfections should start at 0"
    );
}

#[test]
fn tb303_each_imperfection_can_be_turned_up() {
    let apart = |knobs: Knobs, reference: &[f32]| {
        let difference: Vec<f32> = held(knobs, PLAIN)
            .iter()
            .zip(reference)
            .map(|(a, b)| a - b)
            .collect();
        decibels(rms(&difference) / rms(reference))
    };
    let clean = held(&[], PLAIN);
    for name in [DRIFT, NOISE, VARIATION] {
        let (half, full) = (apart(&[(name, 0.5)], &clean), apart(&[(name, 1.0)], &clean));
        assert!(
            half > -60.0 && full > half + 3.0,
            "{name} should change the sound, and more so at 1, but differs by {half:.1} and {full:.1} dB"
        );
    }
    let one = held(&[(VARIATION, 1.0), (UNIT, 1.0)], PLAIN);
    let other = apart(&[(VARIATION, 1.0), (UNIT, 2.0)], &one);
    assert!(
        other > -20.0,
        "two units should differ, but are {other:.1} dB apart"
    );
    assert_eq!(
        one,
        held(&[(VARIATION, 1.0), (UNIT, 1.0)], PLAIN),
        "a unit should sound the same every time"
    );
}

/// How many semitones the note is off, by its tenth harmonic. Reaches just past
/// a semitone, short of the harmonics next to it.
fn semitones_off(sound: &[f32], ms: u64) -> f64 {
    let level = |semitones: f64| {
        let hz = 10.0 * LOW_C_HZ * 2.0_f64.powf(semitones / 12.0);
        level_at(sound, ms, hz)
    };
    let loudest = |around: f64, step: f64, steps: i32| {
        (-steps..=steps)
            .map(|index| around + f64::from(index) * step)
            .max_by(|&a, &b| level(a).total_cmp(&level(b)))
            .expect("there are steps to choose from")
    };
    // The peak is a semitone wide, so coarse steps cannot miss it.
    loudest(loudest(0.0, 0.15, 8), 0.02, 7)
}

/// How far one harmonic stands above the fundamental of a note that is some
/// semitones off.
fn brightness(sound: &[f32], ms: u64, harmonic: f64, semitones: f64) -> f64 {
    let hz = LOW_C_HZ * 2.0_f64.powf(semitones / 12.0);
    level_at(sound, ms, harmonic * hz) - level_at(sound, ms, hz)
}

fn range(values: &[f64]) -> (f64, f64) {
    values.iter().fold((f64::MAX, f64::MIN), |(low, high), &x| {
        (low.min(x), high.max(x))
    })
}

/// The lowest and highest measurement of the sixteen units at full variation.
fn over_units(knobs: Knobs, measure: impl Fn(&[f32]) -> f64 + Sync) -> (f64, f64) {
    let measure_unit = &|unit: u8| {
        let mut knobs = knobs.to_vec();
        knobs.extend([(VARIATION, 1.0), (UNIT, f32::from(unit))]);
        measure(&held(&knobs, PLAIN))
    };
    let values: Vec<f64> = std::thread::scope(|scope| {
        let units: Vec<_> = (1..=16)
            .map(|unit| scope.spawn(move || measure_unit(unit)))
            .collect();
        units
            .into_iter()
            .map(|unit| unit.join().expect("a unit should render"))
            .collect()
    });
    range(&values)
}

/// An open filter that stands still.
const OPEN: [(&str, f32); 3] = [(CUTOFF, 1.0), (ENV_MOD, 0.0), (RESONANCE, 0.0)];

#[test]
fn tb303_drift_wanders_in_pitch_and_cutoff_but_stays_in_tune() {
    const SECONDS: u64 = 10;
    let sound = |drift| {
        let mut knobs = OPEN.to_vec();
        knobs.push((DRIFT, drift));
        play(&knobs, &[(0, LOW_C, PLAIN)], SECONDS * SECOND)
    };
    let (steady, wandering) = (sound(0.0), sound(1.0));
    let times = || (100..SECONDS * 1000 - 200).step_by(400);
    let pitches: Vec<f64> = times().map(|ms| semitones_off(&wandering, ms)).collect();
    let (low, high) = range(&pitches);
    assert!(
        -0.27 < low && low < -0.1 && 0.1 < high && high < 0.27,
        "the pitch should wander up to a quarter semitone both ways, but goes from {low:.2} to {high:.2}"
    );
    let brighter: Vec<f64> = times()
        .zip(&pitches)
        .map(|(ms, &off)| {
            brightness(&wandering, ms, 12.0, off) - brightness(&steady, ms, 12.0, 0.0)
        })
        .collect();
    let (low, high) = range(&brighter);
    assert!(
        (0.7..3.0).contains(&(high - low)),
        "the cutoff should wander too, but the 12th harmonic goes from {low:.2} to {high:.2} dB"
    );
}

#[test]
fn tb303_units_differ_in_tuning_but_stay_in_tune() {
    let (low, high) = over_units(&OPEN, |sound| semitones_off(sound, 300));
    assert!(
        -0.21 < low && low < -0.1 && 0.1 < high && high < 0.21,
        "units should be up to a fifth of a semitone off both ways, but go from {low:.2} to {high:.2}"
    );
}

#[test]
fn tb303_units_differ_in_cutoff_resonance_envelope_and_decay() {
    let spread = |(low, high): (f64, f64)| high - low;
    let short = |cutoff, env_mod| {
        [
            (CUTOFF, cutoff),
            (ENV_MOD, env_mod),
            (RESONANCE, 0.0),
            (DECAY, 0.0),
        ]
    };
    let cutoff = spread(over_units(&short(0.6, 0.0), |sound| {
        brightness(sound, 800, 12.0, semitones_off(sound, 800))
    }));
    // Resonance takes bass away.
    let low = [
        (CUTOFF, 1.0),
        (ENV_MOD, 0.0),
        (RESONANCE, 0.25),
        (DECAY, 0.0),
    ];
    let resonance = spread(over_units(&low, |sound| level_at(sound, 800, LOW_C_HZ)));
    let envelope = spread(over_units(&short(0.3, 0.3), |sound| {
        let off = semitones_off(sound, 800);
        brightness(sound, 0, 6.0, off) - brightness(sound, 800, 6.0, off)
    }));
    // The part of the sweep that is over half way through.
    let sweep = [
        (CUTOFF, 0.3),
        (ENV_MOD, 0.6),
        (RESONANCE, 0.0),
        (DECAY, 0.7),
    ];
    let decay = spread(over_units(&sweep, |sound| {
        let off = semitones_off(sound, 800);
        let [start, middle, end] = [0, 400, 800].map(|ms| brightness(sound, ms, 8.0, off));
        (start - middle) / (start - end)
    }));
    for (what, spread, least) in [
        ("cutoff, in dB of the 12th harmonic", cutoff, 5.0),
        ("resonance, in dB of bass", resonance, 3.0),
        ("envelope modulation, in dB of sweep", envelope, 2.3),
        ("decay, in parts of the sweep", decay, 0.06),
    ] {
        assert!(
            spread > least,
            "units should differ in {what}, by more than {least}, but do by {spread:.3}"
        );
    }
}

#[test]
fn tb303_velocity_switches_the_accent() {
    let sound = |velocity| held(&[], velocity);
    assert_eq!(
        sound(1),
        sound(PLAIN),
        "velocity below 100 should change nothing"
    );
    assert_eq!(
        sound(ACCENTED),
        sound(127),
        "every velocity from 100 up should be the same accent"
    );
    let louder = decibels(rms(&sound(ACCENTED)[..960]) / rms(&sound(PLAIN)[..960]));
    assert!(
        (2.0..8.0).contains(&louder),
        "an accent should start a note some 2 to 8 dB louder, but is {louder:.1} dB"
    );
    let brighter = |resonance| {
        let bright = |velocity| {
            let sound = held(&[(ACCENT, 1.0), (RESONANCE, resonance)], velocity);
            level_at(&sound, 0, TOP_HZ) - level_at(&sound, 0, LOW_C_HZ)
        };
        bright(ACCENTED) - bright(PLAIN)
    };
    let (sharp, swelling) = (brighter(0.0), brighter(1.0));
    assert!(
        sharp > 6.0,
        "a full accent should open the filter further, but adds {sharp:.1} dB"
    );
    assert!(
        swelling < sharp - 4.0,
        "resonance should turn the start of an accent into a swell, but it adds {swelling:.1} dB against {sharp:.1}"
    );
}

/// How much brighter the last of four notes is than the first, in sixteenths at
/// 120 bpm. Only the accent moves the filter.
fn climb_over_four_notes(resonance: f32, velocity: u8) -> f64 {
    const SIXTEENTH_MS: u64 = 125;
    const SIXTEENTH: u64 = SIXTEENTH_MS * SECOND / 1000;
    const LAST: u64 = 3;
    let notes: Vec<_> = (0..=LAST)
        .flat_map(|step| {
            let start = step * SIXTEENTH;
            [
                (start, LOW_C, velocity),
                (start + SIXTEENTH * 5 / 6, LOW_C, 0),
            ]
        })
        .collect();
    let knobs = [
        (CUTOFF, 0.0),
        (ENV_MOD, 0.0),
        (RESONANCE, resonance),
        (ACCENT, 1.0),
    ];
    let sound = play(&knobs, &notes, (LAST + 2) * SIXTEENTH);
    let brightness = |step: u64| {
        let ms = step * SIXTEENTH_MS + 10;
        level_at(&sound, ms, 10.0 * LOW_C_HZ) - level_at(&sound, ms, LOW_C_HZ)
    };
    brightness(LAST) - brightness(0)
}

#[test]
fn tb303_accents_in_a_row_climb_when_resonance_is_up() {
    let accented = climb_over_four_notes(1.0, ACCENTED);
    assert!(
        accented > 2.0,
        "the fourth accent should be brighter than the first, but adds {accented:.1} dB"
    );
    let plain = climb_over_four_notes(1.0, PLAIN);
    assert!(
        plain.abs() < 0.2,
        "plain notes should all be alike, but the fourth differs by {plain:.1} dB"
    );
    let dry = climb_over_four_notes(0.0, ACCENTED);
    assert!(
        dry < accented / 2.0,
        "without resonance accents should hardly climb, but add {dry:.1} dB"
    );
}

#[test]
fn tb303_square_narrows_as_the_pitch_rises() {
    // A pulse of width w has harmonics of sin(pi * n * w) / n. At w = 0.5 the
    // second is missing, so its level tells how far the width is from that.
    let second = |note: u8| {
        let hz = LOW_C_HZ * 2.0_f64.powf(f64::from(note - LOW_C) / 12.0);
        let sound = play(
            &[(WAVEFORM, 1.0), (CUTOFF, 1.0), (RESONANCE, 0.0)],
            &[(0, note, PLAIN)],
            SECOND,
        );
        level_at(&sound, 300, 2.0 * hz) - level_at(&sound, 300, hz)
    };
    let (middle, high) = (second(LOW_C + 12), second(LOW_C + 36));
    assert!(
        high > middle + 3.0,
        "three octaves up the pulse should be far from even, but its second harmonic is {high:.1} dB against {middle:.1}"
    );
}

#[test]
fn tb303_accented_notes_ignore_the_decay_knob() {
    let late = |decay, velocity| {
        let sound = held(&[(ENV_MOD, 0.8), (DECAY, decay)], velocity);
        level_at(&sound, 300, LOW_C_HZ * 10.0) - level_at(&sound, 300, LOW_C_HZ)
    };
    let accented = (late(1.0, ACCENTED) - late(0.0, ACCENTED)).abs();
    assert!(
        accented < 0.25,
        "an accent should always use the shortest decay, but the knob moves it {accented:.2} dB"
    );
    let plain = late(1.0, PLAIN) - late(0.0, PLAIN);
    assert!(
        plain > 10.0,
        "a longer decay should keep a plain note bright, but adds only {plain:.1} dB"
    );
}

#[test]
fn tb303_overlapping_notes_slide_and_separate_notes_do_not() {
    const NEXT: u64 = SECOND / 2;
    let bright = [(CUTOFF, 1.0), (ENV_MOD, 0.8)];
    let play_two = |first_ends| {
        let mut notes = [
            (0, LOW_C, PLAIN),
            (NEXT, OCTAVE_UP, PLAIN),
            (first_ends, LOW_C, 0),
        ];
        notes.sort_by_key(|note| note.0);
        play(&bright, &notes, SECOND)
    };
    let slid = play_two(NEXT + GAP);
    let separate = play_two(NEXT - GAP);

    // How far the new pitch stands out from one between the two notes.
    let pitch_share = |sound: &[f32], ms| {
        level_at(sound, ms, 2.0 * LOW_C_HZ) - level_at(sound, ms, 1.7 * LOW_C_HZ)
    };
    let arrived = pitch_share(&slid, 700);
    assert!(
        arrived > 20.0,
        "a slide should reach the new note, but it stands out by only {arrived:.1} dB"
    );
    let gliding = pitch_share(&separate, 500) - pitch_share(&slid, 500);
    assert!(
        gliding > 10.0,
        "a slide should still be on its way where a separate note has arrived, but differs by {gliding:.1} dB"
    );

    // Envelope: a separate note opens the filter again, a slide does not.
    let top = |sound: &[f32]| level_at(sound, 510, TOP_HZ);
    let reopened = top(&separate) - top(&slid);
    assert!(
        reopened > 6.0,
        "only a separate note should restart the envelope, but it adds {reopened:.1} dB"
    );
}

/// Two notes an octave apart, the second slid to after an eighth of a second.
fn slide_between(first: u8, second: u8) -> Vec<f32> {
    const NEXT: u64 = SECOND / 8;
    play(
        &[(RESONANCE, 0.75), (DECAY, 0.6), (ACCENT, 1.0)],
        &[
            (0, LOW_C, first),
            (NEXT, OCTAVE_UP, second),
            (NEXT + GAP, LOW_C, 0),
        ],
        SECOND / 2,
    )
}

#[test]
fn tb303_accents_on_slid_notes_do_not_jolt_the_filter() {
    let top = |sound: &[f32]| level_at(sound, 130, TOP_HZ);
    let start = |sound: &[f32]| rms(&sound[6240..7680]);
    let plain = slide_between(PLAIN, PLAIN);
    let into_accent = slide_between(PLAIN, ACCENTED);
    let louder = decibels(start(&into_accent) / start(&plain));
    assert!(
        louder > 1.0,
        "sliding to an accent should make it louder, but adds {louder:.1} dB"
    );
    let brighter = top(&into_accent) - top(&plain);
    assert!(
        brighter > -1.5,
        "sliding to an accent should not shut the filter, but takes {brighter:.1} dB"
    );
    let accented = slide_between(ACCENTED, ACCENTED);
    let out_of_accent = slide_between(ACCENTED, PLAIN);
    let reopened = top(&out_of_accent) - top(&accented);
    assert!(
        reopened < 6.0,
        "sliding out of an accent should not open the filter again, but adds {reopened:.1} dB"
    );
}

#[test]
fn tb303_releasing_a_note_returns_to_the_one_still_held() {
    let tapped = SECOND / 4;
    let sound = play(
        &[],
        &[
            (0, LOW_C, PLAIN),
            (tapped, OCTAVE_UP, PLAIN),
            (2 * tapped, OCTAVE_UP, 0),
            (3 * tapped, LOW_C, 0),
        ],
        SECOND,
    );
    let low = level_at(&sound, 640, LOW_C_HZ) - level_at(&sound, 400, LOW_C_HZ);
    assert!(
        low > 20.0,
        "the held low note should sound again, but its pitch rises by only {low:.1} dB"
    );
    let end = sound[(3 * tapped + SECOND / 10) as usize..]
        .iter()
        .fold(0.0_f32, |peak, x| peak.max(x.abs()));
    assert!(
        end < 1.0e-6,
        "releasing the last key should end the sound, but it peaks at {end}"
    );
}

#[test]
fn tb303_slide_knob_sets_the_glide() {
    const NEXT_MS: u64 = 250;
    const DEFAULT_SLIDE_MS: f32 = 22.0;
    let slid = |knobs| {
        play(
            knobs,
            &[
                (0, LOW_C, PLAIN),
                (SECOND / 4, OCTAVE_UP, PLAIN),
                (SECOND / 4 + GAP, LOW_C, 0),
            ],
            SECOND / 2,
        )
    };
    // How far the new pitch stands out from one between the two notes.
    let arrived = |sound: &[f32]| {
        level_at(sound, NEXT_MS, 2.0 * LOW_C_HZ) - level_at(sound, NEXT_MS, 1.6 * LOW_C_HZ)
    };
    let default = slid(&[]);
    assert_eq!(
        default,
        slid(&[(SLIDE_MS, DEFAULT_SLIDE_MS)]),
        "the default should be 22 ms, which is 93 % of the way after 60 ms"
    );
    let steps = [
        arrived(&slid(&[(SLIDE_MS, 1.0)])),
        arrived(&default),
        arrived(&slid(&[(SLIDE_MS, 100.0)])),
    ];
    assert!(
        steps[0] > steps[1] + 3.0 && steps[1] > steps[2] + 3.0,
        "1, 22 and 100 ms should each glide more slowly, but the new pitch stands out by {steps:.1?} dB"
    );
}

#[test]
fn tb303_level_knob_goes_from_silence_to_4_db_more() {
    let loudness = |level| rms(&held(&[(LEVEL, level)], PLAIN));
    assert!(
        loudness(0.0) < 1.0e-9,
        "the bottom of the level knob should be silent"
    );
    let more = decibels(loudness(1.0) / rms(&held(&[], PLAIN)));
    assert!(
        (more - 4.44).abs() < 0.05,
        "the top of the level knob should add 4.4 dB, but adds {more:.2} dB"
    );
}

#[test]
fn tb303_loudness_fades_while_held_and_ends_with_the_note() {
    let sound = play(
        &[(ENV_MOD, 0.0), (RESONANCE, 0.0)],
        &[(0, LOW_C, PLAIN), (SECOND, LOW_C, 0)],
        SECOND + SECOND / 2,
    );
    let fade = decibels(rms_at(&sound, 900) / rms_at(&sound, 400));
    assert!(
        (-3.5..-2.5).contains(&fade),
        "half a second should cost a held note about 3 dB, as in the TB-303, but costs {fade:.1} dB"
    );
    let end = sound[SECOND as usize + 4800..]
        .iter()
        .fold(0.0_f32, |peak, x| peak.max(x.abs()));
    assert!(
        end < 1.0e-6,
        "100 ms after its end a note should be silent, but peaks at {end}"
    );
}

#[test]
fn tb303_back_to_back_notes_do_not_drop_out() {
    const MIDDLE_C: u8 = LOW_C + 24;
    /// One cycle of middle C.
    const CYCLE: usize = 183;
    let next = SECOND / 4;
    let sound = play(
        &[],
        &[
            (0, MIDDLE_C, PLAIN),
            (next, MIDDLE_C, 0),
            (next, MIDDLE_C, PLAIN),
        ],
        SECOND / 2,
    );
    let next = next as usize;
    let dip = decibels(rms(&sound[next..next + CYCLE]) / rms(&sound[next - CYCLE..next]));
    assert!(
        dip > -1.0,
        "a note that starts as another ends should not dip, but drops {dip:.1} dB"
    );
}

#[test]
fn tb303_stays_below_full_scale_at_its_default_level() {
    const LOUDEST_NOTE: u8 = LOW_C + 7;
    for corner in 0..32 {
        let knob = |bit: u32| if corner >> bit & 1 == 1 { 1.0 } else { 0.0 };
        let knobs = [
            (CUTOFF, knob(0)),
            (RESONANCE, knob(1)),
            (ENV_MOD, knob(2)),
            (WAVEFORM, knob(3)),
            (ACCENT, knob(4)),
        ];
        let peak = play(&knobs, &[(0, LOUDEST_NOTE, ACCENTED)], SECOND / 5)
            .iter()
            .fold(0.0_f32, |peak, x| peak.max(x.abs()));
        assert!(
            (0.01..1.0).contains(&peak),
            "{knobs:?} should be audible and below full scale, but peaks at {peak}"
        );
    }
}

#[test]
fn tb303_tune_knob_moves_the_pitch_in_semitones() {
    let sound = held(&[(TUNE, 12.0)], PLAIN);
    let octave = level_at(&sound, 300, 2.0 * LOW_C_HZ) - level_at(&sound, 300, LOW_C_HZ);
    assert!(
        octave > 40.0,
        "12 semitones up should leave nothing at the old pitch, but only {octave:.1} dB separate them"
    );
}
