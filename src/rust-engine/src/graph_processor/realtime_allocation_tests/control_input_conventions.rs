//! Rendered proof that built-in control inputs read the unit and default they
//! declare (issue #62), through the production kernel path.
//!
//! The envelope probes run at 1 kHz, so one millisecond is one frame.

use super::*;

/// About -42 dBFS, just below the default gate threshold of -40 dB. Every
/// non-zero bin of a constant reads the constant's own level.
const QUIET_LEVEL: f32 = 1.0 / 128.0;
/// About -36 dBFS, just above the default gate threshold.
const AUDIBLE_LEVEL: f32 = 1.0 / 64.0;
/// About +0.4 dBFS, just above the highest threshold.
const LOUD_LEVEL: f32 = -1.05;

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

/// Unclamped, 40 dBFS is far above the signal and would gate every bin.
#[test]
fn a_spectral_threshold_above_its_range_reads_as_zero_decibels() {
    let rendered = gated(LOUD_LEVEL, Some(40.0));

    assert_signal(
        &rendered[VOICE_PROBE_FRAMES..],
        &spectral_fade_in(LOUD_LEVEL),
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
