//! Rendered proof of the `modulation-semantics` scenarios (issue #8), through
//! the production kernel path.
//!
//! Every probe runs at 1 kHz, so one millisecond is one frame.

use super::*;
use crate::diagnostics::error_codes;

/// Frames in one probe block.
const BLOCK: usize = VOICE_PROBE_FRAMES;
/// An ADSR attack of this many milliseconds rises by 1/32 per frame.
const ATTACK_FRAMES: f32 = 32.0;
/// An LFO at this rate repeats every eight frames at 1 kHz.
const FAST_LFO_HZ: f32 = 125.0;
/// An LFO at this rate repeats every 25 frames at 1 kHz, so it is part-way
/// through a cycle at frames 20 and 32 and a restart at either would be visible.
const SLOW_LFO_HZ: f32 = 40.0;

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

/// The stolen-voice probe's attack outlasts the two blocks the voice is held,
/// so the steal interrupts it.
const STOLEN_ATTACK_FRAMES: f32 = 64.0;
/// The slew's glide time, one frame per millisecond.
const GLIDE_FRAMES: f32 = 32.0;
/// A constant -1 audio signal scaled by an in-voice ADSR, slew and LFO.
fn stateful_voice() -> String {
    format!(
        r#"    modules:
      - {{ id: level, type: curve_mapper, defaults: {{ scale: 0.0, offset: -1.0 }} }}
      - {{ id: source, type: control_to_audio }}
      - {{ id: env, type: adsr, defaults: {{ attack: {STOLEN_ATTACK_FRAMES} }} }}
      - {{ id: target, type: curve_mapper, defaults: {{ scale: 0.0, offset: 1.0 }} }}
      - {{ id: glide, type: slew, defaults: {{ glide: 1.0, time_ms: {GLIDE_FRAMES} }} }}
      - {{ id: lfo, type: lfo, defaults: {{ rate: {SLOW_LFO_HZ} }} }}
      - {{ id: by_env, type: gain }}
      - {{ id: by_slew, type: gain }}
      - {{ id: by_lfo, type: gain }}
    connections:
      - {{ from: level.value, to: source.in }}
      - {{ from: source.out, to: by_env.audio_in }}
      - {{ from: voice.gate, to: env.gate }}
      - {{ from: env.value, to: by_env.gain }}
      - {{ from: by_env.audio_out, to: by_slew.audio_in }}
      - {{ from: target.value, to: glide.value }}
      - {{ from: glide.value, to: by_slew.gain }}
      - {{ from: by_slew.audio_out, to: by_lfo.audio_in }}
      - {{ from: lfo.value, to: by_lfo.gain }}"#
    )
}

/// A one-voice processor around [`stateful_voice`].
fn stateful_voice_processor() -> RealtimeGraphProcessor {
    event_processor(
        &event_voice_patch("", "audio", "by_lfo.audio_out", &stateful_voice()),
        BLOCK,
        std::path::Path::new("."),
        &PreparedSamplerAssets::empty(),
    )
}

#[test]
fn a_stolen_voice_renders_like_a_never_used_voice() {
    let [first, held, stolen] = held_then_stolen_event_voice(&mut stateful_voice_processor(), 64);
    let mut never_used = stateful_voice_processor();
    let mut fresh = block_buses(1, BLOCK);
    never_used.note_on(64, 100);
    render_block(&mut never_used, &mut fresh);

    let expected: Vec<f32> = (0..BLOCK)
        .map(|frame| {
            let envelope = frame as f32 / STOLEN_ATTACK_FRAMES;
            let slewed = 1.0 - (1.0 - 1.0 / GLIDE_FRAMES).powi(frame as i32 + 1);
            -envelope * slewed * lfo_at(SLOW_LFO_HZ, frame)
        })
        .collect();
    assert_signal(&fresh[0][0], &expected);
    assert_eq!(
        stolen.as_slice(),
        fresh[0][0].as_slice(),
        "at the steal, 32 frames in, the slew is at 1 - (31/32)^32 = 0.64, not 0, and the LFO \
         32 * 40 / 1000 = 1.28 cycles round, not at phase 0; both restart"
    );
    assert_eq!(first, stolen);
    assert_ne!(held, first, "the voice must have advanced before the steal");
}

/// A note-on restarts an envelope whether or not it was reset, so only a note
/// released on its note-on frame, which releases from the level the envelope
/// holds, shows that the steal cleared it.
#[test]
fn a_stolen_voice_released_on_its_note_on_frame_is_as_silent_as_a_never_used_voice() {
    let mut reused = stateful_voice_processor();
    let mut never_used = stateful_voice_processor();
    let mut outputs = block_buses(1, BLOCK);
    let [mut held, mut stolen, mut fresh] = [[0.0; BLOCK]; 3];

    let allocations = count_current_thread_allocations(|| {
        reused.note_on(60, 100);
        for _ in 0..2 {
            render_block(&mut reused, &mut outputs);
        }
        held.copy_from_slice(&outputs[0][0]);
        for (processor, block) in [(&mut reused, &mut stolen), (&mut never_used, &mut fresh)] {
            processor.note_on(64, 100);
            processor.note_off(64);
            render_block(processor, &mut outputs);
            block.copy_from_slice(&outputs[0][0]);
        }
    });

    assert_eq!(allocations, 0);
    assert_ne!(held, [0.0; BLOCK], "the held note was sounding");
    assert_eq!(fresh, [0.0; BLOCK], "a release from level 0 stays at 0");
    assert_eq!(
        stolen, fresh,
        "the held envelope reached 31/64 of its attack; releasing from it would be audible"
    );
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

/// Root patch of one `control_multiply` whose operands are host controls.
fn multiply_patch(operands: &[&str]) -> String {
    let inputs: String = operands
        .iter()
        .map(|port| {
            format!(
                "  - {{ name: {port}, direction: input, signal: control, channels: 1, maps_to: product.{port} }}\n"
            )
        })
        .collect();
    format!(
        "ports:\n{inputs}  - {{ name: master, direction: output, signal: control, channels: 1, maps_from: product.{} }}\nmodules:\n  - {{ id: product, type: {} }}\nconnections: []\n",
        builtin_ports::VALUE,
        module_types::CONTROL_MULTIPLY
    )
}

#[test]
fn control_multiply_renders_the_signed_product_without_realtime_allocation() {
    let outputs = render_characterization_buses(
        &multiply_patch(&[builtin_ports::BASE, builtin_ports::FACTOR]),
        &[
            (builtin_ports::BASE, &[[0.5, -0.5, 2.0, -4.0]]),
            (builtin_ports::FACTOR, &[[-0.25, 0.5, 1.5, -0.5]]),
        ],
        1,
    );

    assert_eq!(
        outputs[0],
        [-0.125, -0.25, 3.0, 2.0],
        "0.5*-0.25, -0.5*0.5, 2*1.5, -4*-0.5"
    );
}

#[test]
fn an_unconnected_factor_leaves_the_base_unchanged() {
    let outputs = render_characterization_buses(
        &multiply_patch(&[builtin_ports::BASE]),
        &[(
            builtin_ports::BASE,
            &[[-0.25; CHARACTERIZATION_BLOCK_FRAMES]],
        )],
        1,
    );

    assert_eq!(
        outputs[0], [-0.25; CHARACTERIZATION_BLOCK_FRAMES],
        "-0.25 * the default factor 1"
    );
}

#[test]
fn an_audio_cable_into_control_multiply_fails_preparation() {
    let patch = load_kernel_patch_str(&format!(
        "ports:\n  - {{ name: master, direction: output, signal: control, channels: 1, maps_from: product.value }}\nmodules:\n  - {{ id: osc, type: {} }}\n  - {{ id: product, type: {} }}\nconnections:\n  - {{ from: osc.audio, to: product.factor }}\n",
        module_types::OSCILLATOR,
        module_types::CONTROL_MULTIPLY
    ))
    .expect("mistyped patch loads");
    let settings = RenderSettings {
        sample_rate_hz: EVENT_PROBE_RATE_HZ,
        block_size_frames: BLOCK as u32,
        duration_frames: BLOCK as u64,
    };

    let error = prepare_kernel_patch(&patch, &settings).expect_err("audio is not a control");

    let codes: Vec<&str> = error
        .diagnostics()
        .errors()
        .map(|diagnostic| diagnostic.error_code())
        .collect();
    assert_eq!(codes, [error_codes::KERNEL_INCOMPATIBLE_SIGNAL_TYPES]);
}

#[test]
fn control_multiply_multiplies_inside_a_poly_voice() {
    let [first, held, stolen] = event_voice(
        "product.value",
        "    modules:\n      - { id: product, type: control_multiply, defaults: { base: -2.0 } }\n    connections:\n      - { from: voice.velocity, to: product.factor }\n",
    );

    let expected = [-2.0 * (100.0 / 127.0); BLOCK];
    assert_signal(&first, &expected);
    assert_signal(&held, &expected);
    assert_signal(&stolen, &expected);
}

#[test]
fn semitones_to_ratio_converts_known_values_without_realtime_allocation() {
    let patch = format!(
        "ports:\n  - {{ name: offset, direction: input, signal: control, channels: 1, maps_to: convert.{} }}\n  - {{ name: master, direction: output, signal: control, channels: 1, maps_from: convert.{} }}\nmodules:\n  - {{ id: convert, type: {} }}\nconnections: []\n",
        builtin_ports::SEMITONES,
        builtin_ports::RATIO,
        module_types::SEMITONES_TO_RATIO
    );

    let outputs =
        render_characterization_buses(&patch, &[("offset", &[[12.0, -12.0, 7.0, 0.0]])], 1);

    assert_signal(&outputs[0], &[2.0, 0.5, 1.498_307, 1.0]);
}

#[test]
fn unconnected_semitones_give_a_ratio_of_exactly_one() {
    let patch = format!(
        "ports:\n  - {{ name: master, direction: output, signal: control, channels: 1, maps_from: convert.{} }}\nmodules:\n  - {{ id: convert, type: {} }}\nconnections: []\n",
        builtin_ports::RATIO,
        module_types::SEMITONES_TO_RATIO
    );

    let outputs = render_characterization_buses(&patch, &[], 1);

    assert_eq!(
        outputs[0], [1.0; CHARACTERIZATION_BLOCK_FRAMES],
        "2^(0 / 12), the default offset of no semitones"
    );
}

/// Note 48 is half the oscillator base ratio, 110 Hz, so at this rate one saw
/// cycle takes sixteen frames and the doubled pitch eight.
const PITCH_PROBE_RATE_HZ: u32 = 1_760;

/// One block of a voice whose pitch is its note ratio times the ratio of
/// `fixed + bend` semitones summed in a `control_mixer`.
fn pitched_voice_block(fixed: f32, bend: f32) -> [f32; BLOCK] {
    let patch = load_kernel_patch_str(&event_voice_patch(
        "",
        "audio",
        "osc.audio",
        &format!(
            r#"    modules:
      - {{ id: fixed, type: curve_mapper, defaults: {{ scale: 0.0, offset: {fixed} }} }}
      - {{ id: bend, type: curve_mapper, defaults: {{ scale: 0.0, offset: {bend} }} }}
      - {{ id: sum, type: control_mixer }}
      - {{ id: convert, type: semitones_to_ratio }}
      - {{ id: pitch, type: control_multiply }}
      - {{ id: osc, type: oscillator, static: {{ waveform: saw }} }}
    connections:
      - {{ from: fixed.value, to: sum.inputs }}
      - {{ from: bend.value, to: sum.inputs }}
      - {{ from: sum.sum, to: convert.semitones }}
      - {{ from: voice.note, to: pitch.base }}
      - {{ from: convert.ratio, to: pitch.factor }}
      - {{ from: pitch.value, to: osc.pitch }}"#
        ),
    ))
    .expect("pitched voice patch loads");
    let settings = RenderSettings {
        sample_rate_hz: PITCH_PROBE_RATE_HZ,
        block_size_frames: BLOCK as u32,
        duration_frames: BLOCK as u64,
    };
    let prepared = prepare_kernel_patch(&patch, &settings).expect("pitched voice patch prepares");
    let mut processor = RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        PITCH_PROBE_RATE_HZ as f32,
        &PreparedSamplerAssets::empty(),
        BLOCK,
    );
    let mut outputs = block_buses(1, BLOCK);

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(48, 100);
        render_block(&mut processor, &mut outputs);
    });

    assert_eq!(allocations, 0);
    std::array::from_fn(|frame| outputs[0][0][frame])
}

#[test]
fn a_summed_offset_and_bend_of_twelve_semitones_doubles_the_oscillator_frequency() {
    let saw = |period: usize| {
        voice_ramp(0, |frame| {
            (frame % period) as f32 / period as f32 * 2.0 - 1.0
        })
    };

    assert_eq!(
        pitched_voice_block(0.0, 0.0),
        saw(16),
        "110 Hz at 1760 Hz repeats every 1760 / 110 frames"
    );
    assert_eq!(
        pitched_voice_block(7.0, 5.0),
        saw(8),
        "2^((7 + 5) / 12) = 2, so 220 Hz repeats every 1760 / 220 frames"
    );
}

/// Modules and cable that give a voice a constant `1.0` audio signal at
/// `source.out`.
const UNITY_SOURCE_MODULES: &str = r#"    modules:
      - { id: level, type: curve_mapper, defaults: { scale: 0.0, offset: 1.0 } }
      - { id: source, type: control_to_audio }"#;
const UNITY_SOURCE_CABLE: &str = r#"    connections:
      - { from: level.value, to: source.in }"#;

/// A one-voice processor whose audio output is `vca.audio_out`: the unity
/// source through `vca`, plus the given `modules` and `cables`.
fn vca_voice(modules: &str, cables: &str) -> RealtimeGraphProcessor {
    event_processor(
        &event_voice_patch(
            "",
            "audio",
            "vca.audio_out",
            &format!(
                "{UNITY_SOURCE_MODULES}\n      - {{ id: vca, type: gain }}\n{modules}\n{UNITY_SOURCE_CABLE}\n      - {{ from: source.out, to: vca.audio_in }}\n{cables}"
            ),
        ),
        BLOCK,
        std::path::Path::new("."),
        &PreparedSamplerAssets::empty(),
    )
}

/// The first `blocks` blocks of a note played at `velocity`.
fn play(processor: &mut RealtimeGraphProcessor, velocity: u8, blocks: usize) -> Vec<f32> {
    let mut outputs = block_buses(1, BLOCK);
    let mut rendered = vec![0.0; blocks * BLOCK];
    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, velocity);
        for block in rendered.chunks_exact_mut(BLOCK) {
            render_block(processor, &mut outputs);
            block.copy_from_slice(&outputs[0][0]);
        }
    });
    assert_eq!(allocations, 0);
    rendered
}

#[test]
fn a_cable_replaces_the_destination_default() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: vca.audio_in }
  - { name: level, direction: input, signal: control, channels: 1, maps_to: vca.gain }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: vca.audio_out }
modules:
  - { id: vca, type: gain, defaults: { gain: 0.75 } }
connections: []
"#,
        &[
            ("source", &[[1.0; CHARACTERIZATION_BLOCK_FRAMES]]),
            ("level", &[[0.25; CHARACTERIZATION_BLOCK_FRAMES]]),
        ],
        1,
    );

    assert_eq!(
        outputs[0], [0.25; CHARACTERIZATION_BLOCK_FRAMES],
        "the cable's 0.25, neither 0.75 + 0.25 nor 0.75 * 0.25"
    );
}

/// A linear `curve_mapper` whose value, depth and base all arrive by cable.
fn modulate_around_base(value: f32, scale: f32, offset: f32) -> Vec<f32> {
    let constant = |sample: f32| [[sample; CHARACTERIZATION_BLOCK_FRAMES]];
    render_characterization_buses(
        r#"
ports:
  - { name: value, direction: input, signal: control, channels: 1, maps_to: shape.value }
  - { name: depth, direction: input, signal: control, channels: 1, maps_to: shape.scale }
  - { name: base, direction: input, signal: control, channels: 1, maps_to: shape.offset }
  - { name: master, direction: output, signal: control, channels: 1, maps_from: shape.value }
modules:
  - { id: shape, type: curve_mapper }
connections: []
"#,
        &[
            ("value", &constant(value)),
            ("depth", &constant(scale)),
            ("base", &constant(offset)),
        ],
        1,
    )
    .remove(0)
}

#[test]
fn additive_modulation_around_a_base_uses_offset_and_scale() {
    assert_signal(
        &modulate_around_base(0.5, 0.4, 0.3),
        &[0.5; CHARACTERIZATION_BLOCK_FRAMES], // 0.5 * 0.4 + 0.3
    );
}

#[test]
fn a_negative_scale_inverts_the_modulation_depth() {
    assert_signal(
        &modulate_around_base(0.5, -0.4, 0.3),
        &[0.1; CHARACTERIZATION_BLOCK_FRAMES], // 0.5 * -0.4 + 0.3
    );
}

#[test]
fn a_modulator_outside_the_unipolar_domain_is_clamped_before_depth() {
    assert_signal(
        &modulate_around_base(-0.5, 0.4, 0.3),
        &[0.3; CHARACTERIZATION_BLOCK_FRAMES], // clamp(-0.5, 0, 1) * 0.4 + 0.3
    );
}

#[test]
fn a_unipolar_lfo_becomes_bipolar_through_scale_and_offset() {
    let mut processor = simple_event_processor(&midi_patch(
        "",
        "  - { id: lfo, type: lfo, defaults: { rate: 250.0 } }\n  - { id: bipolar, type: curve_mapper, defaults: { scale: 2.0, offset: -1.0 } }\n",
        &["bipolar.value"],
        "  - { from: lfo.value, to: bipolar.value }\n",
    ));
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);

    render_block(&mut processor, &mut outputs);

    // One cycle is four frames: the LFO reads 0.5, 1, 0.5, 0, each doubled less one.
    assert_signal(&outputs[0][0], &[0.0, 1.0, 0.0, -1.0]);
}

#[test]
fn base_gain_envelope_and_velocity_multiply_to_a_known_level() {
    let mut processor = vca_voice(
        r#"      - { id: env, type: adsr, defaults: { attack: 2.0, decay: 10.0, sustain: 0.8 } }
      - { id: by_env, type: control_multiply, defaults: { base: 0.5 } }
      - { id: by_velocity, type: control_multiply }"#,
        r#"      - { from: voice.gate, to: env.gate }
      - { from: env.value, to: by_env.factor }
      - { from: by_env.value, to: by_velocity.base }
      - { from: voice.velocity, to: by_velocity.factor }
      - { from: by_velocity.value, to: vca.gain }"#,
    );

    let rendered = play(&mut processor, 100, 2);

    // The 2 ms attack and 10 ms decay are over before the second block.
    assert_signal(&rendered[BLOCK..], &[0.5 * 0.8 * (100.0 / 127.0); BLOCK]);
}

#[test]
fn unrouted_velocity_does_not_change_level() {
    let quiet = play(&mut vca_voice("", ""), 32, 2);
    let loud = play(&mut vca_voice("", ""), 127, 2);

    assert_eq!(quiet, loud);
    assert_eq!(loud, [1.0; 2 * BLOCK], "the unity source at default gain 1");
}

#[test]
fn routed_velocity_scales_level_linearly() {
    let mut processor = vca_voice("", "      - { from: voice.velocity, to: vca.gain }");

    let rendered = play(&mut processor, 100, 2);

    assert_signal(&rendered, &[100.0 / 127.0; 2 * BLOCK]);
}

#[test]
fn a_velocity_response_curve_is_an_explicit_module() {
    let mut processor = vca_voice(
        "      - { id: response, type: curve_mapper, static: { curve: exponential } }",
        "      - { from: voice.velocity, to: response.value }\n      - { from: response.value, to: vca.gain }",
    );

    let rendered = play(&mut processor, 64, 1);

    assert_signal(&rendered, &[(64.0 / 127.0) * (64.0 / 127.0); BLOCK]);
}

#[test]
fn velocity_holds_through_the_release_until_the_voice_is_freed() {
    let mut processor = vca_voice(
        r#"      - { id: env, type: adsr, defaults: { attack: 2.0, decay: 10.0, sustain: 1.0, release: 32.0 } }
      - { id: by_velocity, type: control_multiply }"#,
        r#"      - { from: voice.gate, to: env.gate }
      - { from: env.value, to: by_velocity.base }
      - { from: voice.velocity, to: by_velocity.factor }
      - { from: by_velocity.value, to: vca.gain }"#,
    );
    play(&mut processor, 100, 1);
    let mut outputs = block_buses(1, BLOCK);
    let mut released = [0.0; 3 * BLOCK];

    let allocations = count_current_thread_allocations(|| {
        processor.note_off(60);
        for block in released.chunks_exact_mut(BLOCK) {
            render_block(&mut processor, &mut outputs);
            block.copy_from_slice(&outputs[0][0]);
        }
    });

    assert_eq!(allocations, 0);
    // A 32 ms release falls from sustain by 1/32 per frame, scaled by 100/127
    // until it ends; the voice then renders silence.
    let expected: Vec<f32> = (0..3 * BLOCK)
        .map(|frame| (1.0 - frame as f32 / 32.0).max(0.0) * (100.0 / 127.0))
        .collect();
    assert_signal(&released, &expected);
}

/// One block of `base + source * depth` as `gain.gain` reads it over a unity
/// signal, with all three operands arriving as public values.
fn base_plus_depth(base: f32, source: f32, depth: f32) -> Vec<f32> {
    let constant = |sample: f32| [[sample; CHARACTERIZATION_BLOCK_FRAMES]];
    render_characterization_buses(
        r#"
ports:
  - { name: unity, direction: input, signal: audio, channels: 1, maps_to: vca.audio_in }
  - { name: base, direction: input, signal: control, channels: 1, maps_to: total.inputs }
  - { name: source, direction: input, signal: control, channels: 1, maps_to: amount.base }
  - { name: depth, direction: input, signal: control, channels: 1, maps_to: amount.factor }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: vca.audio_out }
modules:
  - { id: amount, type: control_multiply }
  - { id: total, type: control_mixer }
  - { id: vca, type: gain }
connections:
  - { from: amount.value, to: total.inputs }
  - { from: total.sum, to: vca.gain }
"#,
        &[
            ("unity", &constant(1.0)),
            ("base", &constant(base)),
            ("source", &constant(source)),
            ("depth", &constant(depth)),
        ],
        1,
    )
    .remove(0)
}

#[test]
fn a_bipolar_source_with_depth_moves_the_destination_around_its_base() {
    assert_eq!(
        base_plus_depth(0.5, -0.5, 0.4),
        [0.3; CHARACTERIZATION_BLOCK_FRAMES],
        "0.5 + (-0.5 * 0.4) = 0.3"
    );
}

#[test]
fn a_macro_and_an_automated_parameter_combine_without_overriding_each_other() {
    let [parameter, automated] = [0.5, 0.2];
    let [macro_up, macro_down] = [0.5, 0.0];
    let depth = 0.4;

    assert_signal(
        &base_plus_depth(parameter, macro_up, depth),
        &[0.7; CHARACTERIZATION_BLOCK_FRAMES], // 0.5 + 0.5 * 0.4
    );
    assert_signal(
        &base_plus_depth(parameter, macro_down, depth),
        &[0.5; CHARACTERIZATION_BLOCK_FRAMES], // 0.5 + 0.0 * 0.4
    );
    assert_signal(
        &base_plus_depth(automated, macro_up, depth),
        &[0.4; CHARACTERIZATION_BLOCK_FRAMES], // 0.2 + 0.5 * 0.4
    );
}

/// One block of `gain` over a constant `0.5` audio signal with `level` cabled
/// into `gain.gain`.
fn gain_over_half(level: f32) -> Vec<f32> {
    let constant = |sample: f32| [[sample; CHARACTERIZATION_BLOCK_FRAMES]];
    render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: vca.audio_in }
  - { name: level, direction: input, signal: control, channels: 1, maps_to: vca.gain }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: vca.audio_out }
modules:
  - { id: vca, type: gain }
connections: []
"#,
        &[("source", &constant(0.5)), ("level", &constant(level))],
        1,
    )
    .remove(0)
}

#[test]
fn a_negative_gain_inverts_polarity() {
    assert_eq!(
        gain_over_half(-1.0),
        [-0.5; CHARACTERIZATION_BLOCK_FRAMES],
        "0.5 * -1.0 = -0.5"
    );
}

#[test]
fn a_cable_above_the_declared_maximum_is_clamped_at_the_destination() {
    assert_eq!(
        gain_over_half(9.0),
        [2.0; CHARACTERIZATION_BLOCK_FRAMES],
        "gain.gain stops at 4.0, so 0.5 * 4.0 = 2.0"
    );
}

#[test]
fn a_cable_below_the_declared_minimum_is_clamped_at_the_destination() {
    assert_eq!(
        gain_over_half(-9.0),
        [-2.0; CHARACTERIZATION_BLOCK_FRAMES],
        "gain.gain stops at -4.0, so 0.5 * -4.0 = -2.0"
    );
}

#[test]
fn an_out_of_range_default_is_clamped_like_a_cable() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: vca.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: vca.audio_out }
modules:
  - { id: vca, type: gain, defaults: { gain: 9.0 } }
connections: []
"#,
        &[("source", &[[0.5; CHARACTERIZATION_BLOCK_FRAMES]])],
        1,
    );

    assert_eq!(
        outputs[0], [2.0; CHARACTERIZATION_BLOCK_FRAMES],
        "the default 9.0 reads as the maximum 4.0, so 0.5 * 4.0 = 2.0"
    );
}

/// `spectral_processor.mix` declares 0..1 and its DSP does not clamp it. During
/// the processor's latency the wet signal is silent, so the output is
/// `0.5 * (1 - mix)` and shows the mix the module read.
#[test]
fn a_base_plus_depth_sum_beyond_the_range_is_clamped_at_the_destination() {
    let constant = |sample: f32| [[sample; CHARACTERIZATION_BLOCK_FRAMES]];
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: dry, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: base, direction: input, signal: control, channels: 1, maps_to: total.inputs }
  - { name: source, direction: input, signal: control, channels: 1, maps_to: amount.base }
  - { name: depth, direction: input, signal: control, channels: 1, maps_to: amount.factor }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }
modules:
  - { id: amount, type: control_multiply }
  - { id: total, type: control_mixer }
  - { id: probe, type: spectral_processor, static: { mode: passthrough } }
connections:
  - { from: amount.value, to: total.inputs }
  - { from: total.sum, to: probe.mix }
"#,
        &[
            ("dry", &constant(0.5)),
            ("base", &constant(0.9)),
            ("source", &constant(1.0)),
            ("depth", &constant(0.4)),
        ],
        1,
    );

    assert_eq!(
        outputs[0], [0.0; CHARACTERIZATION_BLOCK_FRAMES],
        "0.9 + 1.0 * 0.4 = 1.3 reads as 1.0, so 0.5 * (1 - 1.0) = 0, not -0.15"
    );
}

#[test]
fn an_unranged_control_input_passes_values_through() {
    let outputs = render_characterization_buses(
        &multiply_patch(&[builtin_ports::BASE]),
        &[(
            builtin_ports::BASE,
            &[[-250.0; CHARACTERIZATION_BLOCK_FRAMES]],
        )],
        1,
    );

    assert_eq!(
        outputs[0], [-250.0; CHARACTERIZATION_BLOCK_FRAMES],
        "control_multiply.base declares no range: -250.0 * 1.0"
    );
}

/// A voice whose unity source is scaled by a cabled `level` outside
/// `gain.gain`'s range.
#[test]
fn a_cable_into_a_poly_child_is_clamped_without_realtime_allocation() {
    for (level, expected) in [(9.0, 4.0), (-9.0, -4.0)] {
        let mut processor = vca_voice(
            &format!(
                "      - {{ id: drive, type: curve_mapper, defaults: {{ scale: 0.0, offset: {level} }} }}"
            ),
            "      - { from: drive.value, to: vca.gain }",
        );

        // `play` asserts that rendering allocates nothing.
        let rendered = play(&mut processor, 100, 2);

        assert_eq!(
            rendered,
            [expected; 2 * BLOCK],
            "the unity source times {level} clamped to {expected}"
        );
    }
}

/// `decay` below 1 is a normalized position over 10..1000 ms, so 0 is the
/// shortest decay and must survive clamping.
#[test]
fn a_normalized_adsr_decay_of_zero_is_inside_the_declared_range() {
    let mut processor = vca_voice(
        r#"      - { id: env, type: adsr, defaults: { attack: 2.0, decay: 0.0, sustain: 0.5 } }"#,
        r#"      - { from: voice.gate, to: env.gate }
      - { from: env.value, to: vca.gain }"#,
    );

    let rendered = play(&mut processor, 100, 2);

    // At 1 kHz the 2 ms attack and the 10 ms decay are over before frame 32.
    assert_signal(&rendered[BLOCK..], &[0.5; BLOCK]);
}

/// `spectral_processor.threshold` is on the unclamped list: its DSP reads 1.0
/// as 40 dB, which its declared -100..0 range would pin to 0, or -40 dB.
#[test]
fn a_spectral_threshold_cable_reaches_the_module_unclamped() {
    let outputs = probe_two_blocks(
        &format!(
            r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: level, type: curve_mapper, defaults: {{ scale: 0.0, offset: 1.0 }} }}
  - {{ id: probe, type: spectral_processor, static: {{ fft_size: {VOICE_PROBE_FRAMES} }} }}
connections:
  - {{ from: level.value, to: probe.threshold }}
"#
        ),
        EVENT_PROBE_RATE_HZ,
        VOICE_PROBE_FRAMES,
        Some(("source", &[SPECTRAL_PROBE_LEVEL; 2 * VOICE_PROBE_FRAMES])),
        &["master"],
    );

    assert_signal(&outputs[0], &[0.0; 2 * VOICE_PROBE_FRAMES]);
}

/// Two map zones of one source: `body` from frame 0 and, one variation step
/// away, `other` from frame [`OTHER_ZONE_START`]. Slice 1 starts at
/// [`LATE_SLICE_START`].
const TIMING_ASSETS: &str = "assets:\n  sample_sources:\n    - id: hit\n      path: hit.wav\n      regions: [{ id: body, start_frame: 0, end_frame: 33 }, { id: other, start_frame: 15, end_frame: 48 }]\n      slices: [{ id: whole, start_frame: 0, end_frame: 48 }, { id: late, start_frame: 24, end_frame: 48 }]\n  sample_maps:\n    - id: kit\n      selection_mode: first_match\n      zones: [{ id: first, region: hit.body, key_range: [0, 127], velocity_range: [1, 127] }, { id: second, region: hit.other, key_range: [0, 127], velocity_range: [1, 127] }]\n";
const OTHER_ZONE_START: usize = 15;
const LATE_SLICE_START: usize = 24;
/// Half way into the 33-frame `body` region: `0.5 × (33 - 1)`.
const HALF_REGION_START: usize = 16;
/// Half way into the 48-frame source the `sampler` plays.
const HALF_SOURCE_START: usize = 24;

/// Play `module` for two blocks, changing `control` to `value` between them,
/// then retrigger and render a third.
fn blocks_around_a_change(
    module: &str,
    event_input: &str,
    control: &str,
    value: f32,
) -> [[f32; BLOCK]; 3] {
    let (directory, _) = sample_fixture("probe", &long_sample());
    let mut processor = event_processor(
        &midi_patch(
            TIMING_ASSETS,
            &format!("  - {module}\n"),
            &["probe.audio"],
            &format!("  - {{ from: midi.events, to: probe.{event_input} }}\n"),
        ),
        BLOCK,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    );
    let slot = processor
        .parameter_slot_index("probe", control)
        .expect("the control has a host parameter slot");
    let mut outputs = block_buses(1, BLOCK);
    let mut blocks = [[0.0; BLOCK]; 3];

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        blocks[0].copy_from_slice(&outputs[0][0]);
        assert!(processor.set_parameter_slot(slot, value));
        render_block(&mut processor, &mut outputs);
        blocks[1].copy_from_slice(&outputs[0][0]);
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        blocks[2].copy_from_slice(&outputs[0][0]);
    });

    assert_eq!(allocations, 0);
    blocks
}

/// One block of [`long_sample`] from `first`, scaled by `level`.
fn sample_block(first: usize, level: f32) -> [f32; BLOCK] {
    voice_ramp(first, |frame| level * (-0.75 + frame as f32 / 128.0))
}

const PLAYER_PROBE: &str =
    "{ id: probe, type: sample_player, static: { source: hit, region: body, channels: 1 } }";
const SLICER_PROBE: &str =
    "{ id: probe, type: sample_slicer, static: { source: hit, slice_table: hit, channels: 1 } }";

#[test]
fn a_next_event_input_changes_the_next_note_and_not_the_sounding_one() {
    let sampler = format!(
        "{{ id: probe, type: sampler, {SAMPLER_STATIC}, defaults: {{ rate: 1.0, start: 0.0 }} }}"
    );
    for (module, event_input, control, value, new_start) in [
        (sampler.as_str(), "trigger", "start", 0.5, HALF_SOURCE_START),
        (
            PLAYER_PROBE,
            "trigger",
            "start_offset",
            0.5,
            HALF_REGION_START,
        ),
        (
            SLICER_PROBE,
            "trigger",
            "slice_index",
            1.0,
            LATE_SLICE_START,
        ),
        (
            SAMPLE_MAP_PLAYER_MODULE,
            "note",
            "start_offset",
            0.5,
            HALF_REGION_START,
        ),
        (
            SAMPLE_MAP_PLAYER_MODULE,
            "note",
            "variation",
            1.0,
            OTHER_ZONE_START,
        ),
    ] {
        let [first, sounding, next] = blocks_around_a_change(module, event_input, control, value);

        assert_signal(&first, &sample_block(0, 1.0));
        assert_eq!(
            sounding,
            sample_block(BLOCK, 1.0),
            "{module}: {control} is latched, so frames 16..32 of the sounding note are those of \
             an unchanged note"
        );
        assert_eq!(
            next,
            sample_block(new_start, 1.0),
            "{module}: the next note reads {control} = {value} and starts at frame {new_start}"
        );
    }
}

#[test]
fn a_live_level_change_is_heard_in_the_block_it_arrives_in() {
    const LEVEL: f32 = 0.5;
    for (module, event_input) in [
        (PLAYER_PROBE, "trigger"),
        (SLICER_PROBE, "trigger"),
        (SAMPLE_MAP_PLAYER_MODULE, "note"),
    ] {
        let [first, sounding, _] = blocks_around_a_change(module, event_input, "level", LEVEL);

        assert_signal(&first, &sample_block(0, 1.0));
        assert_eq!(
            sounding,
            sample_block(BLOCK, LEVEL),
            "{module}: from frame 16 the sounding note is scaled by 0.5"
        );
    }
}

/// Large enough that multiplying it by itself overflows `f32` to an infinity.
const OVERFLOWING_OPERAND: f32 = 1.0e38;

/// Recognises the value a case's cable must deliver.
type Delivered = fn(f32) -> bool;

/// `sample_player.level` declares 0..4 and reads a non-finite value as 1. A
/// clamp that caught one would render 4 for `+inf` and silence for the others.
#[test]
fn a_non_finite_cable_reaches_a_ranged_input_unchanged() {
    let overflow = |id: &str, base: f32| {
        format!(
            "  - {{ id: {id}, type: control_multiply, defaults: {{ base: {base:e}, factor: {OVERFLOWING_OPERAND:e} }} }}\n"
        )
    };
    // An infinity times zero is NaN.
    let not_a_number = format!(
        "{}  - {{ id: drive, type: control_multiply, defaults: {{ factor: 0.0 }} }}\n",
        overflow("huge", OVERFLOWING_OPERAND)
    );
    let cases: [(String, &str, Delivered); 3] = [
        (overflow("drive", OVERFLOWING_OPERAND), "", |value| {
            value == f32::INFINITY
        }),
        (overflow("drive", -OVERFLOWING_OPERAND), "", |value| {
            value == f32::NEG_INFINITY
        }),
        (
            not_a_number,
            "  - { from: huge.value, to: drive.base }\n",
            f32::is_nan,
        ),
    ];
    let (directory, _) = sample_fixture("probe", &long_sample());
    for (modules, source_cable, is_delivered) in cases {
        let mut processor = event_processor(
            &midi_patch(
                TIMING_ASSETS,
                &format!("  - {PLAYER_PROBE}\n{modules}"),
                &["probe.audio", "drive.value"],
                &format!(
                    "  - {{ from: midi.events, to: probe.trigger }}\n  - {{ from: drive.value, to: probe.level }}\n{source_cable}"
                ),
            ),
            BLOCK,
            directory.path(),
            &PreparedSamplerAssets::empty(),
        );
        let mut outputs = block_buses(2, BLOCK);

        let allocations = count_current_thread_allocations(|| {
            processor.note_on(60, 100);
            render_block(&mut processor, &mut outputs);
        });

        assert_eq!(allocations, 0);
        assert!(
            outputs[1][0].iter().all(|&value| is_delivered(value)),
            "the case only proves pass-through if the cable carries the non-finite value: {:?}",
            outputs[1][0]
        );
        assert_eq!(
            outputs[0][0],
            sample_block(0, 1.0),
            "the player reads the unclamped non-finite level as 1, so the sample plays as recorded"
        );
    }
}
