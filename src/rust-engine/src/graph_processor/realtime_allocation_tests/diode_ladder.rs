//! `algorithm: diode_ladder` through whole patches.

use super::filter_adjustments::refusal;
use super::*;

const RATE_HZ: u32 = 48_000;
const FRAMES: usize = 64;

fn patch(settings: &str) -> String {
    format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: osc, type: oscillator }}
  - id: probe
    type: filter
    static: {{ {settings} }}
    defaults: {{ cutoff: 0.8, resonance: 0.7 }}
connections:
  - {{ from: osc.audio, to: probe.audio_in }}
"#
    )
}

/// Also checks that rendering does not allocate, and that reset starts over.
fn render(settings: &str) -> Vec<f32> {
    probe_two_blocks(&patch(settings), RATE_HZ, FRAMES, None, &["master"]).remove(0)
}

#[test]
fn a_patch_can_choose_the_diode_ladder_and_oversample_it() {
    let diode = render("algorithm: diode_ladder");
    assert_ne!(
        diode,
        render("algorithm: moog"),
        "because the two ladders sound different"
    );
    assert_ne!(
        diode,
        render("algorithm: diode_ladder, oversampling: 2"),
        "because its saturation gains from oversampling as the Moog's does"
    );
}

#[test]
fn a_stolen_voice_starts_its_diode_ladder_empty() {
    for oversampling in [1, 2] {
        let probe = format!(
            "{{ id: probe, type: filter, static: {{ algorithm: diode_ladder, oversampling: {oversampling} }} }}"
        );
        assert_stolen_voice_restarts(RATE_HZ, "probe.audio_out", &audio_voice(&probe));
    }
}

#[test]
fn a_diode_ladder_refuses_adjustments_with_the_reason() {
    let settings =
        "algorithm: diode_ladder, adjustments: [{ name: tight, type: low_cut, at: feedback }]";
    let message = refusal(&patch(settings));
    let reason = "adjustments need algorithm: moog, not diode_ladder";
    assert!(
        message.contains(reason),
        "because a setting is never silently ignored: '{message}' should contain '{reason}'"
    );
}
