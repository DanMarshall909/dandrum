//! The parts modelled on circuits, through whole patches. The helpers also
//! check that rendering does not allocate, and that reset starts over.

use super::*;

const RATE_HZ: u32 = 48_000;
const FRAMES: usize = 256;

fn wave(waveform: &str) -> Vec<f32> {
    let patch = format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: osc.audio }}
modules:
  - {{ id: osc, type: oscillator, static: {{ waveform: {waveform} }} }}
connections: []
"#
    );
    probe_two_blocks(&patch, RATE_HZ, FRAMES, None, &["master"]).remove(0)
}

#[test]
fn a_patch_can_choose_the_circuit_waveforms() {
    let (plain, clean) = (wave("saw"), wave("clean_saw"));
    // The first jump of 220 Hz comes at frame 218.2. Away from the start and
    // from there the clean saw is the plain one, a few frames later.
    for frame in 60..200 {
        let lag = (plain[frame] - clean[frame]) / (2.0 * 220.0 / RATE_HZ as f32);
        assert!(
            (0.0..5.0).contains(&lag),
            "the clean saw should follow the plain one, but is {lag} frames late at {frame}"
        );
    }
    let step = |sound: &[f32]| {
        sound[200..240]
            .windows(2)
            .map(|pair| pair[0] - pair[1])
            .fold(0.0, f32::max)
    };
    assert!(
        step(&clean) < 0.9 * step(&plain),
        "the clean saw should round its jump off, but falls by {} in one frame",
        step(&clean)
    );
    assert_ne!(
        wave("transistor_square"),
        wave("square"),
        "because the transistor square is not a plain one"
    );
}

#[test]
fn a_stolen_voice_starts_its_circuit_waveform_over() {
    for waveform in ["clean_saw", "transistor_square"] {
        assert_stolen_voice_restarts(
            RATE_HZ,
            "probe.audio",
            &format!(
                "    modules:\n      - {{ id: probe, type: oscillator, static: {{ waveform: {waveform} }} }}\n    connections: []"
            ),
        );
    }
}

#[test]
fn a_stolen_voice_starts_its_accent_sweep_empty() {
    assert_stolen_voice_restarts(
        1_000,
        "promote.out",
        r#"    modules:
      - { id: probe, type: accent_sweep, defaults: { resonance: 1.0 } }
      - { id: promote, type: control_to_audio }
      - { id: level, type: curve_mapper, defaults: { scale: 0.0, offset: 1.0 } }
    connections:
      - { from: level.value, to: probe.value }
      - { from: probe.value, to: promote.in }"#,
    );
}

/// At no resonance an accent of 1 drives 50 kilohms (an empty charge beside
/// the output) through 47, less the diode's share.
#[test]
fn an_accent_sweep_takes_its_threshold_off_first() {
    for (threshold, expected) in [(None, 0.463_918), (Some(0.5), 0.257_732)] {
        let threshold = threshold.map_or(String::new(), |level| format!(", threshold: {level}"));
        let patch = format!(
            r#"
ports:
  - {{ name: master, direction: output, signal: control, channels: 1, maps_from: probe.value }}
modules:
  - {{ id: level, type: curve_mapper, defaults: {{ scale: 0.0, offset: 1.0 }} }}
  - {{ id: probe, type: accent_sweep, defaults: {{ resonance: 0{threshold} }} }}
connections:
  - {{ from: level.value, to: probe.value }}
"#
        );
        let output = render_characterization_buses(&patch, &[], 1).remove(0);
        assert!(
            (output[0] - expected).abs() < 1e-5,
            "the output should start at {expected}, but starts at {}",
            output[0]
        );
    }
}
