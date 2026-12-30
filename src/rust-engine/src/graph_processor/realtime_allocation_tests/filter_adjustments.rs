//! Filter adjustments through whole patches: the control inputs they add, and
//! the lists a patch may not ask for.

use super::*;

const RATE_HZ: u32 = 48_000;
const FRAMES: usize = 64;
const DIRT: &str = "{ name: dirt, type: saturate, at: feedback, amount: 0.25, bias: 0.1 }";

/// A Moog filter with `adjustments`, its input at `port` driven by the host.
fn patch(adjustments: &str, port: &str) -> String {
    format!(
        r#"
ports:
  - {{ name: source, direction: input, signal: control, channels: 1, maps_to: probe.{port} }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: osc, type: oscillator }}
  - id: probe
    type: filter
    static: {{ algorithm: moog, adjustments: [{adjustments}] }}
    defaults: {{ cutoff: 0.8, resonance: 0.7 }}
connections:
  - {{ from: osc.audio, to: probe.audio_in }}
"#
    )
}

fn driven(adjustments: &str, port: &str, samples: &[f32; 2 * FRAMES]) -> Vec<f32> {
    let source = Some(("source", samples.as_slice()));
    probe_two_blocks(
        &patch(adjustments, port),
        RATE_HZ,
        FRAMES,
        source,
        &["master"],
    )
    .remove(0)
}

fn held(adjustments: &str, port: &str, value: f32) -> Vec<f32> {
    driven(adjustments, port, &[value; 2 * FRAMES])
}

/// Every case also passes the realtime allocation and reset checks of
/// `probe_two_blocks`.
#[test]
fn a_cable_moves_an_adjustment_by_name_within_its_range() {
    let built = |amount: &str, bias: &str| {
        let adjustment = format!(
            "{{ name: dirt, type: saturate, at: feedback, amount: {amount}, bias: {bias} }}"
        );
        // `gain` does nothing in a Moog filter.
        held(&adjustment, "gain", 0.5)
    };
    for (port, value, expected) in [
        ("dirt", 0.8, built("0.8", "0.1")),
        ("dirt", -3.0, built("0", "0.1")),
        ("dirt", 9.0, built("1", "0.1")),
        ("dirt_bias", -0.6, built("0.25", "-0.6")),
        ("dirt_bias", -7.0, built("0.25", "-1")),
        ("dirt", f32::NAN, built("0.25", "0.1")),
    ] {
        assert_signal(&held(DIRT, port, value), &expected);
    }
    assert_ne!(
        built("0.8", "0.1"),
        built("0.25", "0.1"),
        "because the amount must be heard"
    );
    assert_ne!(
        built("0.25", "-0.6"),
        built("0.25", "0.1"),
        "because the bias must be heard"
    );
}

#[test]
fn an_adjustment_moves_within_a_block_and_beside_others() {
    let list = format!("{{ name: tight, type: low_cut, at: feedback, frequency: 80 }}, {DIRT}");
    let mut stepped = [0.25; 2 * FRAMES];
    stepped[40..].fill(1.0);
    let moved = driven(&list, "dirt", &stepped);
    let still = held(&list, "dirt", 0.25);
    assert_eq!(
        moved[..40],
        still[..40],
        "because the amount has not moved yet"
    );
    assert_ne!(
        moved[40..FRAMES],
        still[40..FRAMES],
        "because the amount moves on its own frame, not at the next block"
    );
}

#[test]
fn a_stereo_filter_adjusts_both_channels() {
    let mono = held(DIRT, "dirt", 0.8);
    let stereo = patch(DIRT, "dirt")
        .replace("signal: audio, channels: 1", "signal: audio, channels: 2")
        .replace(
            "type: oscillator",
            "type: oscillator, static: { channels: 2 }",
        )
        .replace("algorithm: moog", "algorithm: moog, channels: 2");
    let patch = load_kernel_patch_str(&stereo).expect("patch loads");
    let settings = RenderSettings {
        sample_rate_hz: RATE_HZ,
        block_size_frames: FRAMES as u32,
        duration_frames: FRAMES as u64,
    };
    let buses = HostBuses::new()
        .with_input("source", 1)
        .with_output("master", 2);
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("patch prepares");
    let mut processor =
        RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        RATE_HZ as f32,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        FRAMES,
    );
    let mut rendered = vec![vec![vec![0.0; FRAMES]; 2]];
    processor.render_root_buses(&[vec![vec![0.8; FRAMES]]], &mut rendered);
    for channel in &rendered[0] {
        assert_signal(channel, &mono[..FRAMES]);
    }
}

#[test]
fn another_module_may_have_its_own_adjustments_setting() {
    let yaml = r#"
module_definitions:
  - type: tone
    static_params:
      - { name: adjustments, type: int, default: 1 }
    ports:
      - { name: out, direction: output, signal: audio, channels: 1, maps_from: osc.audio }
    modules:
      - { id: osc, type: oscillator }
    connections: []
ports:
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: tone.out }
modules:
  - { id: tone, type: tone, static: { adjustments: 3 } }
connections: []
"#;
    if let Err(diagnostics) = load_kernel_patch_str(yaml) {
        panic!("because only a filter's adjustments are a list: {diagnostics}");
    }
}

#[test]
fn an_empty_list_is_the_plain_filter() {
    let plain = patch("", "gain").replace(", adjustments: []", "");
    let samples = [0.5; 2 * FRAMES];
    let source = Some(("source", samples.as_slice()));
    assert_eq!(
        held("", "gain", 0.5),
        probe_two_blocks(&plain, RATE_HZ, FRAMES, source, &["master"]).remove(0),
        "because no adjustment must not change a sample"
    );
}

#[test]
fn a_stolen_voice_starts_its_adjusted_filter_empty() {
    assert_stolen_voice_restarts(
        RATE_HZ,
        "probe.audio_out",
        &audio_voice(&format!(
            "{{ id: probe, type: filter, static: {{ adjustments: [{DIRT}, \
             {{ name: tight, type: low_cut, at: output, frequency: 200 }}] }} }}"
        )),
    );
}

/// Why `yaml` does not load or prepare.
pub(super) fn refusal(yaml: &str) -> String {
    let settings = RenderSettings {
        sample_rate_hz: RATE_HZ,
        block_size_frames: FRAMES as u32,
        duration_frames: FRAMES as u64,
    };
    match load_kernel_patch_str(yaml) {
        Err(diagnostics) => diagnostics.to_string(),
        Ok(patch) => crate::preparation::prepare_kernel_patch(&patch, &settings)
            .map(|_| ())
            .expect_err("because the list cannot work")
            .to_string(),
    }
}

#[test]
fn a_list_that_cannot_work_is_refused_with_the_reason() {
    let weight = "{ name: weight, type: bass_compensation }";
    for (yaml, reason) in [
        (
            patch(DIRT, "gain").replace("algorithm: moog", "algorithm: biquad"),
            "filter adjustments need algorithm: moog, not biquad",
        ),
        (
            patch("{ name: cutoff, type: bass_compensation }", "gain"),
            "input 'cutoff' has a name the filter already uses",
        ),
        (
            patch("{ name: mode, type: bass_compensation }", "gain"),
            "input 'mode' has a name the filter already uses",
        ),
        (
            patch(
                &format!("{DIRT}, {{ name: dirt_bias, type: bass_compensation }}"),
                "gain",
            ),
            "input 'dirt_bias' has a name the filter already uses",
        ),
        (
            patch(
                &format!("{weight}, {}", weight.replace("weight", "more")),
                "gain",
            ),
            "one bass_compensation",
        ),
        (
            patch("{ name: a, type: wobble }", "gain"),
            "filter adjustment 1: unknown variant `wobble`",
        ),
    ] {
        let message = refusal(&yaml);
        assert!(
            message.contains(reason),
            "because a list is never silently ignored: '{message}' should contain '{reason}'"
        );
    }
}

#[test]
fn a_command_line_override_reaches_an_adjustment() {
    let overridden = |name: &str, value: &str| {
        let mut patch = load_kernel_patch_str(&patch(DIRT, "gain")).expect("patch loads");
        let result = patch.apply_cli_override("probe", name, value, None);
        result.map(|()| {
            patch.root().nodes()[1]
                .port_default_overrides()
                .get(name)
                .copied()
        })
    };
    assert_eq!(
        overridden("dirt", "0.75").ok(),
        Some(Some(0.75)),
        "because an adjustment is an input like any other"
    );
    for (name, value, reason) in [
        ("dirt", "1.5", "outside its declared range"),
        ("mud", "0.5", "mud"),
        ("adjustments", "[]", "cannot replace a list"),
    ] {
        let message = overridden(name, value)
            .expect_err("because the override is wrong")
            .to_string();
        assert!(
            message.contains(reason),
            "'{message}' should contain '{reason}'"
        );
    }
}
