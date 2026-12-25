//! Rendered proof of the `modulation-semantics` scenarios (issue #8), through
//! the production kernel path.
//!
//! Every probe runs at 1 kHz, so one millisecond is one frame.

use super::*;

/// Frames in one probe block.
const BLOCK: usize = VOICE_PROBE_FRAMES;
/// An ADSR attack of this many milliseconds rises by 1/32 per frame.
const ATTACK_FRAMES: f32 = 32.0;
/// An LFO at this rate repeats every eight frames at 1 kHz.
const FAST_LFO_HZ: f32 = 125.0;
/// An LFO at this rate repeats every two probe blocks at 1 kHz, so a restart at
/// a block boundary would be visible.
const SLOW_LFO_HZ: f32 = 31.25;

/// Frame `frame` of the unipolar sine an LFO at `rate_hz` renders from reset.
fn lfo_at(rate_hz: f32, frame: usize) -> f32 {
    let cycles = frame as f32 * rate_hz / EVENT_PROBE_RATE_HZ as f32;
    0.5 + 0.5 * (cycles * std::f32::consts::TAU).sin()
}

/// A patch whose poly voices sum onto `master`. `root` adds root modules and
/// `root_cables` routes them; `voice_ports`, `tail` and `voice` define the voice.
fn poly_patch(voice_ports: &str, tail: &str, voice: &str, root: &str, root_cables: &str) -> String {
    format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: voices.audio }}
module_definitions:
  - type: modulated_voice
    ports:
      - {{ name: audio, direction: output, signal: audio, channels: 1, maps_from: {tail} }}
{voice_ports}
{voice}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: voices, type: poly, static: {{ definition: modulated_voice, max_voices: 2, allocation: {} }} }}
{root}
connections:
  - {{ from: midi.events, to: voices.notes }}
{root_cables}
"#,
        crate::kernel::POLY_ALLOCATION_OLDEST_STEAL
    )
}

#[test]
fn held_voices_keep_their_own_envelopes_and_read_one_shared_lfo() {
    let mut processor = simple_event_processor(&poly_patch(
        "      - { name: shared, direction: input, signal: control, channels: 1, maps_to: by_lfo.gain }",
        "by_lfo.audio_out",
        r#"    modules:
      - { id: level, type: curve_mapper, defaults: { scale: 0.0, offset: -1.0 } }
      - { id: source, type: control_to_audio }
      - { id: env, type: adsr, defaults: { attack: 32.0 } }
      - { id: by_env, type: gain }
      - { id: by_lfo, type: gain }
    connections:
      - { from: level.value, to: source.in }
      - { from: source.out, to: by_env.audio_in }
      - { from: voice.gate, to: env.gate }
      - { from: env.value, to: by_env.gain }
      - { from: by_env.audio_out, to: by_lfo.audio_in }"#,
        &format!("  - {{ id: lfo, type: lfo, defaults: {{ rate: {FAST_LFO_HZ} }} }}"),
        "  - { from: lfo.value, to: voices.shared }",
    ));
    let mut outputs = block_buses(1, BLOCK);
    let mut rendered = [0.0; 2 * BLOCK];
    let second_note_frame = BLOCK + 4;

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        rendered[..BLOCK].copy_from_slice(&outputs[0][0]);
        processor.note_on_at(64, 100, 4);
        render_block(&mut processor, &mut outputs);
        rendered[BLOCK..].copy_from_slice(&outputs[0][0]);
    });

    assert_eq!(allocations, 0);
    let expected: Vec<f32> = (0..2 * BLOCK)
        .map(|frame| {
            let first = frame as f32 / ATTACK_FRAMES;
            let second = frame.saturating_sub(second_note_frame) as f32 / ATTACK_FRAMES;
            -(first + second) * lfo_at(FAST_LFO_HZ, frame)
        })
        .collect();
    assert_signal(&rendered, &expected);
}

/// A constant -1 audio signal scaled by an in-voice ADSR, slew and LFO.
const STATEFUL_VOICE: &str = r#"    modules:
      - { id: level, type: curve_mapper, defaults: { scale: 0.0, offset: -1.0 } }
      - { id: source, type: control_to_audio }
      - { id: env, type: adsr, defaults: { attack: 32.0 } }
      - { id: target, type: curve_mapper, defaults: { scale: 0.0, offset: 1.0 } }
      - { id: glide, type: slew, defaults: { glide: 1.0, time_ms: 32.0 } }
      - { id: lfo, type: lfo, defaults: { rate: 125.0 } }
      - { id: by_env, type: gain }
      - { id: by_slew, type: gain }
      - { id: by_lfo, type: gain }
    connections:
      - { from: level.value, to: source.in }
      - { from: source.out, to: by_env.audio_in }
      - { from: voice.gate, to: env.gate }
      - { from: env.value, to: by_env.gain }
      - { from: by_env.audio_out, to: by_slew.audio_in }
      - { from: target.value, to: glide.value }
      - { from: glide.value, to: by_slew.gain }
      - { from: by_slew.audio_out, to: by_lfo.audio_in }
      - { from: lfo.value, to: by_lfo.gain }"#;

#[test]
fn a_stolen_voice_renders_like_a_never_used_voice() {
    let processor = || {
        event_processor(
            &event_voice_patch("", "audio", "by_lfo.audio_out", STATEFUL_VOICE),
            BLOCK,
            std::path::Path::new("."),
            &PreparedSamplerAssets::empty(),
        )
    };
    let [first, held, stolen] = held_then_stolen_event_voice(&mut processor(), 64);
    let mut never_used = processor();
    let mut fresh = block_buses(1, BLOCK);
    never_used.note_on(64, 100);
    render_block(&mut never_used, &mut fresh);

    let expected: Vec<f32> = (0..BLOCK)
        .map(|frame| {
            let envelope = frame as f32 / ATTACK_FRAMES;
            let slewed = 1.0 - (31.0_f32 / 32.0).powi(frame as i32 + 1);
            -envelope * slewed * lfo_at(FAST_LFO_HZ, frame)
        })
        .collect();
    assert_signal(&fresh[0][0], &expected);
    assert_eq!(stolen.as_slice(), fresh[0][0].as_slice());
    assert_eq!(first, stolen);
    assert_ne!(held, first, "the voice must have advanced before the steal");
}

#[test]
fn a_shared_lfo_keeps_its_phase_when_a_new_note_starts() {
    let mut processor = simple_event_processor(&poly_patch(
        "      - { name: shared, direction: input, signal: control, channels: 1, maps_to: by_lfo.gain }",
        "by_lfo.audio_out",
        r#"    modules:
      - { id: level, type: curve_mapper, defaults: { scale: 0.0, offset: -1.0 } }
      - { id: source, type: control_to_audio }
      - { id: by_lfo, type: gain }
    connections:
      - { from: level.value, to: source.in }
      - { from: source.out, to: by_lfo.audio_in }"#,
        &format!("  - {{ id: lfo, type: lfo, defaults: {{ rate: {SLOW_LFO_HZ} }} }}"),
        "  - { from: lfo.value, to: voices.shared }",
    ));
    let mut outputs = block_buses(1, BLOCK);
    let mut rendered = [0.0; 3 * BLOCK];
    let first_note_frame = BLOCK + 4;
    let second_note_frame = 2 * BLOCK;

    let allocations = count_current_thread_allocations(|| {
        for (index, block) in rendered.chunks_exact_mut(BLOCK).enumerate() {
            match index {
                1 => processor.note_on_at(60, 100, 4),
                2 => processor.note_on(64, 100),
                _ => {}
            }
            render_block(&mut processor, &mut outputs);
            block.copy_from_slice(&outputs[0][0]);
        }
    });

    assert_eq!(allocations, 0);
    let expected: Vec<f32> = (0..3 * BLOCK)
        .map(|frame| {
            let voices = u8::from(frame >= first_note_frame) + u8::from(frame >= second_note_frame);
            -f32::from(voices) * lfo_at(SLOW_LFO_HZ, frame)
        })
        .collect();
    assert_signal(&rendered, &expected);
}
