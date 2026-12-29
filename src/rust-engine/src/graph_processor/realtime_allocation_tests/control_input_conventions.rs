//! Rendered proof that built-in control inputs read the unit and default they
//! declare (issue #62), through the production kernel path.
//!
//! The envelope probes run at 1 kHz, so one millisecond is one frame.

use super::*;

use crate::kernel::builtins::FILTER_CUTOFF_DEFAULT;

/// About -42 dBFS, just below the default gate threshold of -40 dB. Every
/// non-zero bin of a constant reads the constant's own level.
const QUIET_LEVEL: f32 = 1.0 / 128.0;
/// About -36 dBFS, just above the default gate threshold.
const AUDIBLE_LEVEL: f32 = 1.0 / 64.0;
/// About +0.4 dBFS, just above the highest threshold.
const LOUD_LEVEL: f32 = -1.05;
/// About -0.4 dBFS, just below the highest threshold.
const NEARLY_FULL_LEVEL: f32 = -0.95;

/// Two blocks of the constant `level` through a spectral gate whose
/// `threshold` input is `threshold`, or unconnected when `None`.
fn gated(level: f32, threshold: Option<f32>) -> Vec<f32> {
    let (module, cable) = match threshold {
        Some(db) => (
            format!(
                "  - {{ id: level, type: curve_mapper, defaults: {{ scale: 0.0, offset: {db} }} }}\n"
            ),
            "\n  - { from: level.value, to: probe.threshold }\n",
        ),
        None => (String::new(), " []\n"),
    };
    probe_two_blocks(
        &format!(
            r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
{module}  - {{ id: probe, type: spectral_processor, static: {{ fft_size: {VOICE_PROBE_FRAMES} }} }}
connections:{cable}"#
        ),
        EVENT_PROBE_RATE_HZ,
        VOICE_PROBE_FRAMES,
        Some(("source", &[level; 2 * VOICE_PROBE_FRAMES])),
        &["master"],
    )
    .remove(0)
}

#[test]
fn an_unconnected_spectral_threshold_gates_at_minus_forty_decibels() {
    assert_signal(&gated(QUIET_LEVEL, None), &[0.0; 2 * VOICE_PROBE_FRAMES]);
    assert_signal(
        &gated(AUDIBLE_LEVEL, None)[VOICE_PROBE_FRAMES..],
        &spectral_fade_in(AUDIBLE_LEVEL),
    );
}

#[test]
fn a_spectral_threshold_in_decibels_below_the_signal_lets_it_through() {
    let rendered = gated(QUIET_LEVEL, Some(-100.0));

    let (latent, sounding) = rendered.split_at(VOICE_PROBE_FRAMES);
    assert_signal(latent, &[0.0; VOICE_PROBE_FRAMES]);
    assert_signal(sounding, &spectral_fade_in(QUIET_LEVEL));
}

/// Unclamped, 40 dBFS is far above both signals and would gate them; a clamp
/// below 0 dBFS would let both through.
#[test]
fn a_spectral_threshold_above_its_range_reads_as_zero_decibels() {
    let rendered = gated(LOUD_LEVEL, Some(40.0));

    assert_signal(
        &rendered[VOICE_PROBE_FRAMES..],
        &spectral_fade_in(LOUD_LEVEL),
    );
    assert_signal(
        &gated(NEARLY_FULL_LEVEL, Some(40.0)),
        &[0.0; 2 * VOICE_PROBE_FRAMES],
    );
}

/// The envelope a note draws: held for `held_blocks` blocks, then released
/// for `released_blocks` more.
fn envelope(defaults: &str, held_blocks: usize, released_blocks: usize) -> Vec<f32> {
    let mut processor = simple_event_processor(&midi_patch(
        "",
        &format!("  - {{ id: probe, type: adsr, defaults: {{ {defaults} }} }}\n"),
        &["probe.value"],
        "  - { from: midi.events, to: probe.gate }\n",
    ));
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);
    let mut rendered = vec![0.0; (held_blocks + released_blocks) * EVENT_BLOCK_FRAMES];

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        for (index, block) in rendered.chunks_exact_mut(EVENT_BLOCK_FRAMES).enumerate() {
            if index == held_blocks {
                processor.note_off(60);
            }
            render_block(&mut processor, &mut outputs);
            block.copy_from_slice(&outputs[0][0]);
        }
    });

    assert_eq!(allocations, 0);
    rendered
}

#[test]
fn an_adsr_time_of_one_is_one_millisecond() {
    let rendered = envelope("attack: 1.0, decay: 1.0, sustain: 0.5", 1, 0);

    assert_signal(&rendered, &[0.0, 1.0, 0.5, 0.5]);
}

#[test]
fn an_adsr_with_zero_attack_and_decay_starts_at_its_sustain_level() {
    let rendered = envelope("attack: 0.0, decay: 0.0, sustain: 0.5", 1, 0);

    assert_signal(&rendered, &[0.5; EVENT_BLOCK_FRAMES]);
}

#[test]
fn an_adsr_with_zero_release_falls_silent_at_note_off() {
    let rendered = envelope("attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.0", 1, 1);

    assert_signal(&rendered, &[1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
}

/// Each stage is timed past the limit the envelope used to stop at: 100 ms of
/// attack, 1000 ms of decay and 3000 ms of release.
#[test]
fn adsr_times_take_effect_across_their_declared_range() {
    let at = |rendered: &[f32], frame: usize| rendered[frame];

    let attack = envelope("attack: 400.0", 26, 0);
    assert_signal(&[at(&attack, 100)], &[0.25]);

    let decay = envelope("attack: 0.0, decay: 4000.0, sustain: 0.0", 251, 0);
    assert_signal(&[at(&decay, 1000)], &[0.75]);

    let release = envelope(
        "attack: 0.0, decay: 0.0, sustain: 1.0, release: 8000.0",
        1,
        501,
    );
    assert_signal(&[at(&release, EVENT_BLOCK_FRAMES + 2000)], &[0.75]);
}

/// One block of the constant `level` through a saturator with no control
/// input connected.
fn saturated(level: f32) -> Vec<f32> {
    render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: sat.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: sat.audio_out }
modules:
  - { id: sat, type: saturator }
connections: []
"#,
        &[("source", &[[level; CHARACTERIZATION_BLOCK_FRAMES]])],
        1,
    )
    .remove(0)
}

#[test]
fn an_unconnected_saturator_adds_no_offset() {
    assert_eq!(
        saturated(0.0),
        [0.0; CHARACTERIZATION_BLOCK_FRAMES],
        "silence in is silence out: an unconnected bias is no offset"
    );
    assert_signal(
        &saturated(0.25),
        &[0.25_f32.tanh(); CHARACTERIZATION_BLOCK_FRAMES],
    );
}

/// Two blocks of `PROBE_SIGNAL` through a compressor at its default -56 dB
/// threshold. `settings` extends its declaration, and a cable carries `level`
/// to its sidechain input, if there is one.
fn compressed(settings: &str, level: Option<f32>) -> Vec<f32> {
    let cable = match level {
        Some(_) => "\n  - { from: level.value, to: probe.sidechain_in }",
        None => " []",
    };
    let level = level.unwrap_or_default();
    probe_two_blocks(
        &format!(
            r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: level, type: curve_mapper, defaults: {{ scale: 0.0, offset: {level:?} }} }}
  - {{ id: probe, type: dynamics-processor{settings} }}
connections:{cable}
"#
        ),
        EVENT_PROBE_RATE_HZ,
        PROBE_BLOCK_FRAMES,
        Some(("source", &PROBE_SIGNAL)),
        &["master"],
    )
    .remove(0)
}

/// A silent sidechain is below the threshold, so nothing is compressed. An
/// unconnected one falls back to the audio input, which
/// `dynamics_processor_compresses_signed_samples_and_resets_without_realtime_allocation`
/// renders.
#[test]
fn a_silent_connected_sidechain_leaves_the_audio_uncompressed() {
    assert_signal(&compressed("", Some(0.0)), &PROBE_SIGNAL);
}

#[test]
fn an_unfed_sidechain_reads_its_default_as_the_level() {
    assert_eq!(
        compressed(", defaults: { sidechain_in: 1.0 }", None),
        compressed("", Some(1.0)),
        "because a default other than 0.0 is a sidechain level"
    );
}

#[test]
fn a_feedback_compressor_ignores_its_sidechain() {
    const FEEDBACK: &str = ", static: { topology: feedback }";

    assert_eq!(
        compressed(FEEDBACK, Some(0.0)),
        compressed(FEEDBACK, None),
        "because it measures its own output"
    );
}

/// A plugin's sidechain bus reaches the module through a root input port.
#[test]
fn a_silent_host_sidechain_leaves_the_audio_uncompressed() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: key, direction: input, signal: control, channels: 1, maps_to: probe.sidechain_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }
modules:
  - { id: probe, type: dynamics-processor }
connections: []
"#,
        &[
            ("source", &[[0.5; CHARACTERIZATION_BLOCK_FRAMES]]),
            ("key", &[[0.0; CHARACTERIZATION_BLOCK_FRAMES]]),
        ],
        1,
    );

    assert_signal(&outputs[0], &[0.5; CHARACTERIZATION_BLOCK_FRAMES]);
}

/// Two blocks of a held voice that compresses a constant 0.5 and maps its input
/// port `key` to the sidechain. `wrapper` is the definition `voices` plays and
/// `cable` what feeds `voices.key`.
fn voice_with_sidechain_port(wrapper: &str, cable: &str) -> Vec<f32> {
    let mut processor = simple_event_processor(&format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: voices.audio }}
module_definitions:
  - type: compressed
    ports:
      - {{ name: key, direction: input, signal: control, channels: 1, maps_to: probe.sidechain_in }}
      - {{ name: audio, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
    modules:
      - {{ id: source, type: control_to_audio, defaults: {{ in: 0.5 }} }}
      - {{ id: probe, type: dynamics-processor }}
    connections:
      - {{ from: source.out, to: probe.audio_in }}
  - type: nested
    ports:
      - {{ name: key, direction: input, signal: control, channels: 1, maps_to: inner.key }}
      - {{ name: audio, direction: output, signal: audio, channels: 1, maps_from: inner.audio }}
    modules:
      - {{ id: inner, type: poly, static: {{ definition: compressed, max_voices: 1, allocation: reject-new }} }}
    connections:
      - {{ from: voice.gate, to: inner.notes }}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: silence, type: curve_mapper, defaults: {{ scale: 0.0, offset: 0.0 }} }}
  - {{ id: voices, type: poly, static: {{ definition: {wrapper}, max_voices: 1, allocation: reject-new }} }}
connections:
  - {{ from: midi.events, to: voices.notes }}
{cable}
"#
    ));
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);
    processor.note_on(60, 100);
    let mut rendered = Vec::new();
    for _ in 0..2 {
        processor.render_root_buses(&[], &mut outputs);
        rendered.extend_from_slice(&outputs[0][0]);
    }
    rendered
}

#[test]
fn a_voice_sidechain_port_counts_as_connected_only_when_a_cable_feeds_it() {
    for wrapper in ["compressed", "nested"] {
        let uncabled = voice_with_sidechain_port(wrapper, "");
        let silent =
            voice_with_sidechain_port(wrapper, "  - { from: silence.value, to: voices.key }");

        assert!(
            uncabled.iter().skip(1).all(|sample| *sample < 0.1),
            "because {wrapper} has no sidechain, its audio of 0.5 is over the threshold: \
             {uncabled:?}"
        );
        assert_signal(&silent, &vec![0.5; silent.len()]);
    }
}

#[test]
fn an_audible_connected_sidechain_compresses_the_audio() {
    let peak = compressed("", Some(1.0))
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));

    assert!(
        peak < 0.1,
        "because a full-scale sidechain is 56 dB over the threshold, got {peak}"
    );
}

/// The settled output of a passthrough processor whose `mix` is `mix`, for a
/// signal that differs on every frame.
#[test]
fn a_spectral_mix_blends_the_processed_signal_with_dry_audio_of_the_same_age() {
    const FFT_SIZE: usize = 4;
    const LATENCY: usize = FFT_SIZE - 1;
    let input: Vec<f32> = (0..2 * VOICE_PROBE_FRAMES)
        .map(|frame| (frame as f32 * 0.7).sin())
        .collect();
    for mix in [0.0, 0.5] {
        let rendered = probe_two_blocks(
            &format!(
                r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: probe, type: spectral_processor, static: {{ fft_size: {FFT_SIZE}, mode: passthrough }}, defaults: {{ mix: {mix:?} }} }}
connections: []
"#
            ),
            EVENT_PROBE_RATE_HZ,
            VOICE_PROBE_FRAMES,
            Some(("source", &input)),
            &["master"],
        )
        .remove(0);

        // The first analysis window fades in over half a frame.
        for frame in LATENCY + FFT_SIZE..rendered.len() {
            let expected = input[frame - LATENCY];
            assert!(
                (rendered[frame] - expected).abs() < 1e-5,
                "because both paths carry the input {LATENCY} frames late at mix {mix}: \
                 frame {frame} was {}, expected {expected}",
                rendered[frame]
            );
        }
    }
}

/// Every algorithm that keeps past samples, as `filter` static arguments.
const FILTER_ALGORITHMS: [&str; 5] = [
    "algorithm: biquad, mode: lowpass",
    "algorithm: biquad, mode: peaking",
    "algorithm: moog",
    "algorithm: comb, comb_type: feedback",
    "algorithm: comb, comb_type: feedforward",
];

fn filtered(algorithm: &str, port: &str, samples: &[f32]) -> Vec<f32> {
    let signal = if port == "audio_in" {
        "audio"
    } else {
        "control"
    };
    let source = if port == "audio_in" {
        ""
    } else {
        "  - { from: level.out, to: probe.audio_in }"
    };
    probe_two_blocks(
        &format!(
            r#"
ports:
  - {{ name: source, direction: input, signal: {signal}, channels: 1, maps_to: probe.{port} }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: level, type: control_to_audio, defaults: {{ in: 0.5 }} }}
  - {{ id: probe, type: filter, static: {{ {algorithm} }}, defaults: {{ cutoff: 1.0, resonance: 0.3 }} }}
connections: {}
"#,
            if source.is_empty() {
                "[]".to_string()
            } else {
                format!("\n{source}")
            }
        ),
        EVENT_PROBE_RATE_HZ,
        PROBE_BLOCK_FRAMES,
        Some(("source", samples)),
        &["master"],
    )
    .remove(0)
}

#[test]
fn a_non_finite_audio_sample_reads_as_silence_in_every_filter() {
    let mut silenced = PROBE_SIGNAL;
    silenced[1] = 0.0;
    for algorithm in FILTER_ALGORITHMS {
        for broken in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut signal = PROBE_SIGNAL;
            signal[1] = broken;
            assert_eq!(
                filtered(algorithm, "audio_in", &signal),
                filtered(algorithm, "audio_in", &silenced),
                "because {broken} must not stay in the filter's state: {algorithm}"
            );
        }
    }
}

#[test]
fn a_non_finite_filter_control_reads_as_its_default() {
    for algorithm in FILTER_ALGORITHMS {
        for (port, default) in [
            ("cutoff", FILTER_CUTOFF_DEFAULT as f32),
            ("resonance", 0.0),
            ("gain", 0.5),
        ] {
            for broken in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let mut control = [default; 2 * PROBE_BLOCK_FRAMES];
                let expected = filtered(algorithm, port, &control);
                control[1] = broken;
                assert_eq!(
                    filtered(algorithm, port, &control),
                    expected,
                    "because {broken} on {port} must not reach the filter's state: {algorithm}"
                );
            }
        }
    }
}

#[test]
fn an_unconnected_stereo_control_input_reads_its_default_on_every_channel() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: promote.out }
modules:
  - { id: promote, type: control_to_audio, static: { channels: 2 }, defaults: { in: -0.25 } }
connections: []
"#,
        &[],
        2,
    );

    for (channel, samples) in outputs.iter().enumerate() {
        assert_eq!(
            samples, &[-0.25; CHARACTERIZATION_BLOCK_FRAMES],
            "because the default belongs to the port, so channel {channel} reads it too"
        );
    }
}
