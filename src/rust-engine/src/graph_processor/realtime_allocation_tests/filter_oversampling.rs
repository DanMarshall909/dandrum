//! The `oversampling` setting of a filter through whole patches.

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
fn oversampling_is_off_unless_the_patch_asks() {
    let plain = render("algorithm: moog");
    assert_eq!(
        plain,
        render("algorithm: moog, oversampling: 1"),
        "because 1 is the default"
    );
    for adjustments in [
        "",
        ", adjustments: [{ name: dirt, type: saturate, at: feedback, amount: 0.5 }]",
    ] {
        let settings = format!("algorithm: moog{adjustments}");
        assert_ne!(
            render(&settings),
            render(&format!("{settings}, oversampling: 2")),
            "because 2 runs the filter at twice the rate"
        );
    }
}

/// Moog's `cutoff` of 0.8 is about 5 kHz whatever the filter's own rate.
#[test]
fn oversampling_leaves_the_cutoff_where_it_is() {
    let energy = |settings: &str| {
        let patch = patch(settings);
        let outputs = probe_two_blocks(&patch, RATE_HZ, 4_096, None, &["master"]);
        outputs[0].iter().map(|sample| sample * sample).sum::<f32>()
    };
    let change = energy("algorithm: moog, oversampling: 2") / energy("algorithm: moog");
    assert!(
        (change - 1.0).abs() < 0.02,
        "because only the finest detail may differ: energy changed by {change}"
    );
}

#[test]
fn a_stolen_voice_starts_its_oversampled_filter_empty() {
    assert_stolen_voice_restarts(
        RATE_HZ,
        "probe.audio_out",
        &audio_voice("{ id: probe, type: filter, static: { oversampling: 2 } }"),
    );
}

#[test]
fn an_oversampling_that_cannot_work_is_refused_with_the_reason() {
    for (settings, reason) in [
        ("oversampling: 3", "oversampling is 3, but must be 1 or 2"),
        ("oversampling: 0", "oversampling is 0, but must be 1 or 2"),
        (
            "algorithm: biquad, oversampling: 2",
            "oversampling needs algorithm: moog or diode_ladder, not biquad",
        ),
    ] {
        let message = refusal(&patch(settings));
        assert!(
            message.contains(reason),
            "because a setting is never silently ignored: '{message}' should contain '{reason}'"
        );
    }
}
