//! Renders the standard library's `exciter` through the checked-in example.

use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::path::Path;

use crate::graph_processor::render_kernel_offline_named_with_inputs;
use crate::kernel::document::load_kernel_patch_str;
use crate::module_reference::{LIB_MACRO, MacroRoots};
use crate::patch::RenderSettings;
use crate::preparation::{
    HostBuses, PreparationContext, prepare_kernel_patch_for_planar_host_with_context,
};
use crate::sample::PreparedSamplerAssets;

const EXAMPLE: &str = include_str!("../../../examples/patches/module-exciter.yaml");
const EXCITER_NODE: &str = "type: $LIB/1.0.0/exciter/exciter.yaml }";
const MONO_EXCITER_NODE: &str = "type: $LIB/1.0.0/exciter/exciter.yaml, static: { channels: 1 } }";
const SAMPLE_RATE_HZ: u32 = 48_000;
/// A tenth of a second, so any multiple of 10 Hz fits a whole number of cycles.
const WINDOW_FRAMES: usize = 4_800;
const DURATION_FRAMES: usize = 2 * WINDOW_FRAMES;
const TONE_PEAK: f64 = 0.25;

fn tone(frequency_hz: f64) -> Vec<f32> {
    (0..DURATION_FRAMES)
        .map(|frame| {
            let cycles = frequency_hz * frame as f64 / f64::from(SAMPLE_RATE_HZ);
            (TONE_PEAK * (TAU * cycles).sin()) as f32
        })
        .collect()
}

fn silence() -> Vec<f32> {
    vec![0.0; DURATION_FRAMES]
}

/// Render `input` through the example, with public controls set from outside.
fn excite(patch_yaml: &str, input: &[Vec<f32>], controls: &[(&str, f32)]) -> Vec<Vec<f32>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let patch = load_kernel_patch_str(patch_yaml).expect("the example loads");
    let mut buses = HostBuses::new()
        .with_input("input", input.len())
        .with_output("master", input.len());
    let mut inputs = BTreeMap::from([("input".to_string(), input.to_vec())]);
    for &(name, value) in controls {
        buses = buses.with_input(name, 1);
        inputs.insert(name.to_string(), vec![vec![value; DURATION_FRAMES]]);
    }
    let prepared = prepare_kernel_patch_for_planar_host_with_context(
        &patch,
        &RenderSettings {
            sample_rate_hz: SAMPLE_RATE_HZ,
            block_size_frames: 128,
            duration_frames: DURATION_FRAMES as u64,
        },
        &buses,
        &PreparationContext::new(manifest, SAMPLE_RATE_HZ).with_macro_roots(
            MacroRoots::new().with_root(LIB_MACRO, manifest.join("module-library")),
        ),
    )
    .expect("the example prepares");
    let mut outputs = render_kernel_offline_named_with_inputs(
        &prepared,
        vec![],
        &PreparedSamplerAssets::empty(),
        &inputs,
    )
    .expect("the example renders");
    outputs.remove(0).1
}

/// Peak level in dBFS of one frequency once the filters have settled.
fn level_db(signal: &[f32], frequency_hz: f64) -> f64 {
    let (mut real, mut imaginary) = (0.0, 0.0);
    for (frame, &sample) in signal[WINDOW_FRAMES..].iter().enumerate() {
        let phase = TAU * frequency_hz * frame as f64 / f64::from(SAMPLE_RATE_HZ);
        real += f64::from(sample) * phase.cos();
        imaginary += f64::from(sample) * phase.sin();
    }
    20.0 * (2.0 * real.hypot(imaginary) / WINDOW_FRAMES as f64).log10()
}

fn assert_level(signal: &[f32], frequency_hz: f64, expected_db: f64) {
    let actual_db = level_db(signal, frequency_hz);
    assert!(
        (actual_db - expected_db).abs() < 0.5,
        "{frequency_hz} Hz is at {actual_db:.1} dB, expected {expected_db} dB"
    );
}

#[test]
fn exciter_adds_even_and_odd_harmonics_to_a_bright_sound() {
    let input = tone(5_000.0);
    for absent_hz in [10_000.0, 15_000.0] {
        assert!(level_db(&input, absent_hz) < -100.0);
    }

    let output = excite(EXAMPLE, &[input, silence()], &[]);

    assert_level(&output[0], 5_000.0, -11.6);
    assert_level(&output[0], 10_000.0, -38.4);
    assert_level(&output[0], 15_000.0, -32.2);
    assert_eq!(output[1], silence(), "the other channel stays silent");
}

#[test]
fn exciter_leaves_a_low_sound_alone() {
    let input = tone(100.0);

    let output = excite(EXAMPLE, &[input.clone(), input.clone()], &[]);

    // The abrupt start of a tone is itself bright, so compare the settled part.
    for channel in &output {
        for (after, before) in channel.iter().zip(&input).skip(WINDOW_FRAMES) {
            assert!((after - before).abs() < 0.001, "{after} against {before}");
        }
    }
}

#[test]
fn exciter_with_no_amount_returns_the_sound_unchanged() {
    let input = [tone(5_000.0), tone(700.0)];

    let output = excite(EXAMPLE, &input, &[("amount", 0.0)]);

    assert_eq!(output, input);
}

#[test]
fn exciter_keeps_silence_silent_at_full_amount_and_drive() {
    let output = excite(
        EXAMPLE,
        &[silence(), silence()],
        &[("amount", 1.0), ("drive", 1.0)],
    );

    assert_eq!(output, [silence(), silence()]);
}

#[test]
fn exciter_placed_in_a_patch_uses_its_own_settings() {
    // The example without its own knobs leaves every setting to the module.
    let bare: String = EXAMPLE
        .lines()
        .filter(|line| {
            !["exciter.frequency", "exciter.drive", "exciter.amount"]
                .iter()
                .any(|port| line.contains(port))
        })
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(bare, EXAMPLE);
    let input = [tone(5_000.0), tone(700.0)];

    assert_eq!(excite(&bare, &input, &[]), excite(EXAMPLE, &input, &[]));
}

#[test]
fn exciter_in_mono_sounds_like_one_side_of_stereo() {
    let mono = EXAMPLE
        .replace("channels: 2", "channels: 1")
        .replace(EXCITER_NODE, MONO_EXCITER_NODE);
    assert!(mono.contains(MONO_EXCITER_NODE));
    let input = tone(5_000.0);

    let stereo = excite(EXAMPLE, &[input.clone(), silence()], &[]);

    assert_eq!(excite(&mono, &[input], &[]), stereo[..1]);
}
