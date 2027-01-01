use super::*;
use crate::builtins::build_definition;
use crate::builtins::module_types;
use crate::graph::{Cable, Graph, ModuleId, ModuleNode, PortRef, SignalType, builtin_ports};
use crate::kernel::builtins::builtin_registry;
use crate::kernel::document::load_kernel_patch_str;
use crate::kernel::{
    Connection as KernelConnection, GraphDefinition, Node, NodeId, Port as KernelPort,
    PortRef as KernelPortRef, StaticArg, StaticValue,
};
use crate::patch::RenderSettings;
use crate::preparation::{
    HostBuses, PreparationContext, prepare_kernel_graph_with_buses,
    prepare_kernel_graph_with_buses_and_context, prepare_kernel_patch,
    prepare_kernel_patch_with_context,
};
use crate::sample::{LoadedSample, PreparedSamplerAssets};
use crate::test_allocator::count_current_thread_allocations;
use std::collections::BTreeMap;

fn oscillator_output_graph() -> Graph {
    Graph::new(
        vec![
            ModuleNode::new(ModuleId::new("osc"), module_types::OSCILLATOR)
                .with_output(builtin_ports::AUDIO, SignalType::Audio),
            ModuleNode::new(ModuleId::new("out"), module_types::AUDIO_OUTPUT)
                .with_input(builtin_ports::LEFT, SignalType::Audio)
                .with_input(builtin_ports::RIGHT, SignalType::Audio),
        ],
        vec![
            Cable::new(
                PortRef::new(ModuleId::new("osc"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("out"), builtin_ports::LEFT),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("osc"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("out"), builtin_ports::RIGHT),
            ),
        ],
    )
}

fn gain_module_node(id: &str) -> ModuleNode {
    let def = build_definition();
    let mut node = ModuleNode::new(ModuleId::new(id), def.module_type());
    for port in def.inputs() {
        node = node.with_input(port.name(), port.signal_type());
    }
    for port in def.outputs() {
        node = node.with_output(port.name(), port.signal_type());
    }
    node
}

fn oscillator_gain_output_graph() -> Graph {
    Graph::new(
        vec![
            ModuleNode::new(ModuleId::new("osc"), module_types::OSCILLATOR)
                .with_output(builtin_ports::AUDIO, SignalType::Audio),
            gain_module_node("gain"),
            ModuleNode::new(ModuleId::new("out"), module_types::AUDIO_OUTPUT)
                .with_input(builtin_ports::LEFT, SignalType::Audio)
                .with_input(builtin_ports::RIGHT, SignalType::Audio),
        ],
        vec![
            Cable::new(
                PortRef::new(ModuleId::new("osc"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("gain"), builtin_ports::AUDIO_IN),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("gain"), builtin_ports::AUDIO_OUT),
                PortRef::new(ModuleId::new("out"), builtin_ports::LEFT),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("gain"), builtin_ports::AUDIO_OUT),
                PortRef::new(ModuleId::new("out"), builtin_ports::RIGHT),
            ),
        ],
    )
}

fn expanded_non_event_arena_graph() -> Graph {
    Graph::new(
        vec![
            ModuleNode::new(ModuleId::new("osc"), module_types::OSCILLATOR)
                .with_output(builtin_ports::AUDIO, SignalType::Audio),
            ModuleNode::new(ModuleId::new("follower"), module_types::ENVELOPE_FOLLOWER)
                .with_input(builtin_ports::AUDIO_IN, SignalType::Audio)
                .with_input(builtin_ports::ATTACK, SignalType::Control)
                .with_input(builtin_ports::RELEASE, SignalType::Control)
                .with_input(builtin_ports::AMOUNT, SignalType::Control)
                .with_input(builtin_ports::OFFSET, SignalType::Control)
                .with_input(builtin_ports::INVERT, SignalType::Control)
                .with_output(builtin_ports::VALUE, SignalType::Control),
            ModuleNode::new(ModuleId::new("mapper"), module_types::CURVE_MAPPER)
                .with_input(builtin_ports::VALUE, SignalType::Control)
                .with_input(builtin_ports::AMOUNT, SignalType::Control)
                .with_input(builtin_ports::BIAS, SignalType::Control)
                .with_input(builtin_ports::SCALE, SignalType::Control)
                .with_input(builtin_ports::OFFSET, SignalType::Control)
                .with_output(builtin_ports::VALUE, SignalType::Control),
            ModuleNode::new(ModuleId::new("filter"), module_types::FILTER)
                .with_input(builtin_ports::AUDIO_IN, SignalType::Audio)
                .with_input(builtin_ports::CUTOFF, SignalType::Control)
                .with_input(builtin_ports::RESONANCE, SignalType::Control)
                .with_input(builtin_ports::GAIN, SignalType::Control)
                .with_output(builtin_ports::AUDIO_OUT, SignalType::Audio),
            ModuleNode::new(ModuleId::new("noise"), module_types::NOISE)
                .with_output(builtin_ports::AUDIO, SignalType::Audio),
            ModuleNode::new(ModuleId::new("multiply"), module_types::MULTIPLY)
                .with_input(builtin_ports::AUDIO_IN, SignalType::Audio)
                .with_input(builtin_ports::GAIN, SignalType::Audio)
                .with_output(builtin_ports::AUDIO_OUT, SignalType::Audio),
            ModuleNode::new(ModuleId::new("mixer"), module_types::AUDIO_MIXER)
                .with_mixing_input(builtin_ports::INPUTS, SignalType::Audio)
                .with_output(builtin_ports::MIX, SignalType::Audio),
            ModuleNode::new(ModuleId::new("out"), module_types::AUDIO_OUTPUT)
                .with_input(builtin_ports::LEFT, SignalType::Audio)
                .with_input(builtin_ports::RIGHT, SignalType::Audio),
        ],
        vec![
            Cable::new(
                PortRef::new(ModuleId::new("osc"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("follower"), builtin_ports::AUDIO_IN),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("follower"), builtin_ports::VALUE),
                PortRef::new(ModuleId::new("mapper"), builtin_ports::VALUE),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("mapper"), builtin_ports::VALUE),
                PortRef::new(ModuleId::new("filter"), builtin_ports::CUTOFF),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("osc"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("filter"), builtin_ports::AUDIO_IN),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("filter"), builtin_ports::AUDIO_OUT),
                PortRef::new(ModuleId::new("multiply"), builtin_ports::AUDIO_IN),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("noise"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("multiply"), builtin_ports::GAIN),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("multiply"), builtin_ports::AUDIO_OUT),
                PortRef::new(ModuleId::new("mixer"), builtin_ports::INPUTS),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("mixer"), builtin_ports::MIX),
                PortRef::new(ModuleId::new("out"), builtin_ports::LEFT),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("mixer"), builtin_ports::MIX),
                PortRef::new(ModuleId::new("out"), builtin_ports::RIGHT),
            ),
        ],
    )
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected.iter()) {
        assert!((actual - expected).abs() < 0.0001);
    }
}

fn sampler_output_graph() -> Graph {
    Graph::new(
        vec![
            ModuleNode::new(ModuleId::new("midi"), module_types::MIDI_INPUT)
                .with_output(builtin_ports::EVENTS, SignalType::Event),
            ModuleNode::new(ModuleId::new("sampler"), module_types::SAMPLER)
                .with_input(builtin_ports::TRIGGER, SignalType::Event)
                .with_input(builtin_ports::RATE, SignalType::Control)
                .with_input(builtin_ports::START, SignalType::Control)
                .with_input(builtin_ports::LOOP_ENABLED, SignalType::Control)
                .with_input(builtin_ports::LOOP_START, SignalType::Control)
                .with_input(builtin_ports::LOOP_END, SignalType::Control)
                .with_output(builtin_ports::AUDIO, SignalType::Audio),
            ModuleNode::new(ModuleId::new("out"), module_types::AUDIO_OUTPUT)
                .with_input(builtin_ports::LEFT, SignalType::Audio)
                .with_input(builtin_ports::RIGHT, SignalType::Audio),
        ],
        vec![
            Cable::new(
                PortRef::new(ModuleId::new("midi"), builtin_ports::EVENTS),
                PortRef::new(ModuleId::new("sampler"), builtin_ports::TRIGGER),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("sampler"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("out"), builtin_ports::LEFT),
            ),
            Cable::new(
                PortRef::new(ModuleId::new("sampler"), builtin_ports::AUDIO),
                PortRef::new(ModuleId::new("out"), builtin_ports::RIGHT),
            ),
        ],
    )
}

fn sampler_assets() -> PreparedSamplerAssets {
    PreparedSamplerAssets::from_samples_by_module(BTreeMap::from([(
        "sampler".to_string(),
        LoadedSample::new(48_000, vec![0.25; 128]),
    )]))
}

#[test]
fn mono_realtime_render_reuses_prepared_capacity_for_repeated_prepared_size_blocks() {
    let graph = oscillator_output_graph();
    let mut processor = RealtimeGraphProcessor::polyphonic_with_sampler_assets_and_max_block_size(
        graph,
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        64,
    );
    let mut left = vec![0.0; 64];
    let mut right = vec![0.0; 64];

    assert_eq!(processor.render(&mut left, &mut right), 64);
    let top_level_capacity = processor.top_level_scratch_capacities();
    let module_output_capacity = processor.module_output_scratch_capacity();
    let pending_event_capacity = processor.pending_event_capacity();
    let voice_count = processor.prepared_voice_count();

    for _ in 0..8 {
        assert_eq!(processor.render(&mut left, &mut right), 64);
        assert_eq!(processor.top_level_scratch_capacities(), top_level_capacity);
        assert_eq!(
            processor.module_output_scratch_capacity(),
            module_output_capacity
        );
        assert_eq!(processor.pending_event_capacity(), pending_event_capacity);
        assert_eq!(processor.prepared_voice_count(), voice_count);
    }
}

#[test]
fn mono_realtime_render_allocation_count_is_zero_for_minimal_arena_path() {
    let graph = oscillator_output_graph();
    let voice_allocation = VoiceAllocation {
        max_voices: 1,
        ..VoiceAllocation::default()
    };
    let mut processor = RealtimeGraphProcessor::polyphonic_with_sampler_assets_and_max_block_size(
        graph,
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &voice_allocation,
        64,
    );
    let mut left = vec![0.0; 64];
    let mut right = vec![0.0; 64];

    assert_eq!(processor.render(&mut left, &mut right), 64);

    let allocation_count = count_current_thread_allocations(|| {
        assert_eq!(processor.render(&mut left, &mut right), 64);
    });

    assert!(processor.last_render_used_arena());
    assert_eq!(allocation_count, 0);
}

#[test]
fn oscillator_gain_output_realtime_render_uses_arena_path() {
    let graph = oscillator_gain_output_graph();
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        duration_frames: 128,
    };
    let (expected_left, expected_right) = render_offline(&graph, &settings, Vec::new());
    let voice_allocation = VoiceAllocation {
        max_voices: 1,
        ..VoiceAllocation::default()
    };
    let mut processor = RealtimeGraphProcessor::polyphonic_with_sampler_assets_and_max_block_size(
        graph,
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &voice_allocation,
        64,
    );
    let mut left = vec![0.0; 64];
    let mut right = vec![0.0; 64];

    assert_eq!(processor.render(&mut left, &mut right), 64);
    assert!(processor.last_render_used_arena());
    assert_eq!(left, expected_left[..64]);
    assert_eq!(right, expected_right[..64]);

    let allocation_count = count_current_thread_allocations(|| {
        assert_eq!(processor.render(&mut left, &mut right), 64);
    });
    assert_eq!(allocation_count, 0);
    assert_eq!(left, expected_left[64..]);
    assert_eq!(right, expected_right[64..]);
}

#[test]
fn expanded_non_event_realtime_render_uses_arena_path_without_allocations() {
    let graph = expanded_non_event_arena_graph();
    let voice_allocation = VoiceAllocation {
        max_voices: 1,
        ..VoiceAllocation::default()
    };
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        duration_frames: 128,
    };
    let (expected_left, expected_right) = render_offline(&graph, &settings, Vec::new());
    let mut processor = RealtimeGraphProcessor::polyphonic_with_sampler_assets_and_max_block_size(
        graph,
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &voice_allocation,
        64,
    );
    let mut left = vec![0.0; 64];
    let mut right = vec![0.0; 64];

    assert_eq!(processor.render(&mut left, &mut right), 64);
    assert!(processor.last_render_used_arena());
    assert_close(&left, &expected_left[..64]);
    assert_close(&right, &expected_right[..64]);

    let allocation_count = count_current_thread_allocations(|| {
        assert_eq!(processor.render(&mut left, &mut right), 64);
    });

    assert!(processor.last_render_used_arena());
    assert_eq!(allocation_count, 0);
    assert_close(&left, &expected_left[64..]);
    assert_close(&right, &expected_right[64..]);
}

#[test]
fn event_driven_realtime_render_reuses_prepared_capacity_for_repeated_prepared_size_blocks() {
    let graph = sampler_output_graph();
    let assets = sampler_assets();
    let mut processor = RealtimeGraphProcessor::polyphonic_with_sampler_assets_and_max_block_size(
        graph,
        48_000.0,
        &assets,
        &VoiceAllocation::default(),
        16,
    );
    let mut left = vec![0.0; 16];
    let mut right = vec![0.0; 16];

    for note in 48..64 {
        processor.note_on(note, 100);
    }
    assert_eq!(processor.render(&mut left, &mut right), 16);
    let top_level_capacity = processor.top_level_scratch_capacities();
    let module_output_capacity = processor.module_output_scratch_capacity();
    let pending_event_capacity = processor.pending_event_capacity();
    let voice_count = processor.prepared_voice_count();

    for note in 48..64 {
        processor.note_on(note, 100);
    }
    assert_eq!(processor.render(&mut left, &mut right), 16);

    assert_eq!(processor.top_level_scratch_capacities(), top_level_capacity);
    assert_eq!(
        processor.module_output_scratch_capacity(),
        module_output_capacity
    );
    assert_eq!(processor.pending_event_capacity(), pending_event_capacity);
    assert_eq!(processor.prepared_voice_count(), voice_count);
}

#[test]
fn prepared_poly_note_routing_performs_no_realtime_allocations() {
    let voice = GraphDefinition::new("allocation_voice")
        .with_port(
            KernelPort::output("level", SignalType::Control, 1).maps_from(KernelPortRef::new(
                NodeId::new("envelope"),
                builtin_ports::VALUE,
            )),
        )
        .with_node(Node::new(NodeId::new("envelope"), module_types::ADSR))
        .with_connection(KernelConnection::new(
            KernelPortRef::new(
                NodeId::new(crate::kernel::VOICE_INTRINSIC_NODE),
                crate::kernel::VOICE_GATE_OUTPUT,
            ),
            KernelPortRef::new(NodeId::new("envelope"), builtin_ports::GATE),
        ));
    let root = GraphDefinition::new("root")
        .with_port(
            KernelPort::output("level", SignalType::Control, 1)
                .maps_from(KernelPortRef::new(NodeId::new("voices"), "level")),
        )
        .with_node(
            Node::new(NodeId::new("voices"), crate::kernel::POLY_DEFINITION)
                .with_static_arg(
                    crate::kernel::POLY_WRAPPED_DEFINITION_PARAM,
                    StaticArg::Literal(StaticValue::String("allocation_voice".to_string())),
                )
                .with_static_arg(
                    crate::kernel::POLY_MAX_VOICES_PARAM,
                    StaticArg::Literal(StaticValue::Int(2)),
                )
                .with_static_arg(
                    crate::kernel::POLY_ALLOCATION_PARAM,
                    StaticArg::Literal(StaticValue::Enum(
                        crate::kernel::POLY_ALLOCATION_OLDEST_STEAL.to_string(),
                    )),
                ),
        );
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        duration_frames: 64,
    };
    let prepared = prepare_kernel_graph_with_buses(
        &root,
        &builtin_registry().with_definition(voice),
        &settings,
        &HostBuses::new().with_output("level", 1),
    )
    .expect("fixed-capacity poly graph prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        64,
    );

    processor.route_poly_note_event_for_test(
        "voices",
        crate::script::ScriptEvent::NoteOn {
            note: 60,
            velocity: 100,
        },
        0,
    );
    let allocation_count = count_current_thread_allocations(|| {
        for note in 61..=72 {
            processor.route_poly_note_event_for_test(
                "voices",
                crate::script::ScriptEvent::NoteOn {
                    note,
                    velocity: 100,
                },
                0,
            );
            processor.route_poly_note_event_for_test(
                "voices",
                crate::script::ScriptEvent::NoteOff { note },
                63,
            );
        }
    });

    assert_eq!(allocation_count, 0);
}

fn prepared_constant_poly(allocation: &str, done_on_gate_event: bool) -> RealtimeGraphProcessor {
    let mut voice =
        GraphDefinition::new("constant_voice")
            .with_port(KernelPort::output("audio", SignalType::Audio, 1).maps_from(
                KernelPortRef::new(NodeId::new("constant"), builtin_ports::OUT),
            ))
            .with_node(
                Node::new(NodeId::new("constant"), module_types::CONTROL_TO_AUDIO)
                    .with_default_override(builtin_ports::IN, 0.25),
            );
    if done_on_gate_event {
        voice = voice.with_port(
            KernelPort::output(crate::kernel::POLY_DONE_OUTPUT, SignalType::Event, 1).maps_from(
                KernelPortRef::new(
                    NodeId::new(crate::kernel::VOICE_INTRINSIC_NODE),
                    crate::kernel::VOICE_GATE_OUTPUT,
                ),
            ),
        );
    }
    let root = GraphDefinition::new("root")
        .with_port(
            KernelPort::output("left", SignalType::Audio, 1)
                .maps_from(KernelPortRef::new(NodeId::new("voices"), "audio")),
        )
        .with_port(
            KernelPort::output("right", SignalType::Audio, 1)
                .maps_from(KernelPortRef::new(NodeId::new("voices"), "audio")),
        )
        .with_node(
            Node::new(NodeId::new("voices"), crate::kernel::POLY_DEFINITION)
                .with_static_arg(
                    crate::kernel::POLY_WRAPPED_DEFINITION_PARAM,
                    StaticArg::Literal(StaticValue::String("constant_voice".to_string())),
                )
                .with_static_arg(
                    crate::kernel::POLY_MAX_VOICES_PARAM,
                    StaticArg::Literal(StaticValue::Int(2)),
                )
                .with_static_arg(
                    crate::kernel::POLY_ALLOCATION_PARAM,
                    StaticArg::Literal(StaticValue::Enum(allocation.to_string())),
                ),
        );
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        duration_frames: 64,
    };
    let prepared = prepare_kernel_graph_with_buses(
        &root,
        &builtin_registry().with_definition(voice),
        &settings,
        &HostBuses::new()
            .with_output("left", 1)
            .with_output("right", 1),
    )
    .expect("constant poly graph prepares");
    RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        64,
    )
}

#[test]
fn full_capacity_poly_activation_mix_and_done_retirement_do_not_allocate() {
    let mut processor = prepared_constant_poly(crate::kernel::POLY_ALLOCATION_REJECT_NEW, true);
    let mut outputs = vec![vec![vec![0.0; 64]]; 2];

    let allocation_count = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        processor.note_on(64, 100);
        assert_eq!(processor.render_root_outputs(&mut outputs), 64);
    });
    assert_eq!(allocation_count, 0);
    assert!(outputs[0][0].iter().all(|sample| *sample == 0.5));
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(
        processor.prepared_poly_runtime_regions()[0].active_voice_count(),
        0
    );

    let reuse_allocations = count_current_thread_allocations(|| {
        assert_eq!(processor.render_root_outputs(&mut outputs), 64);
        processor.note_on(67, 100);
        processor.note_on(72, 100);
        assert_eq!(processor.render_root_outputs(&mut outputs), 64);
    });
    assert_eq!(reuse_allocations, 0);
    assert!(outputs[0][0].iter().all(|sample| *sample == 0.5));
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(
        processor.prepared_poly_runtime_regions()[0].active_voice_count(),
        0
    );

    assert_eq!(processor.render_root_outputs(&mut outputs), 64);
    assert!(
        outputs
            .iter()
            .flatten()
            .flatten()
            .all(|sample| *sample == 0.0)
    );
}

#[test]
fn poly_note_to_control_renders_and_releases_without_allocation() {
    let patch = load_kernel_patch_str(include_str!(
        "../../../../examples/patches/module-impulse-tone.yaml"
    ))
    .expect("impulse tone example loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        duration_frames: 128,
    };
    let prepared = prepare_kernel_patch(&patch, &settings).expect("impulse tone prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        64,
    );
    let mut outputs = vec![vec![vec![0.0; 64]; 2]];
    let mut note_was_audible = false;

    let allocation_count = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        assert_eq!(processor.render_root_outputs(&mut outputs), 64);
        note_was_audible = outputs[0][0].iter().any(|sample| sample.abs() > 0.001);
        processor.note_off(60);
        assert_eq!(processor.render_root_outputs(&mut outputs), 64);
    });
    assert_eq!(allocation_count, 0);
    assert!(note_was_audible);
    assert!(
        outputs[0]
            .iter()
            .all(|channel| channel.iter().any(|sample| sample.abs() > 0.001)),
        "the envelope's release is heard after the note ends"
    );
}

#[test]
fn poly_drum_decay_and_stereo_impulse_render_without_allocation() {
    let patch = load_kernel_patch_str(include_str!(
        "../../../../examples/patches/drums/drum-909-kick.yaml"
    ))
    .expect("909 kick example loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        duration_frames: 64,
    };
    let prepared = prepare_kernel_patch(&patch, &settings).expect("909 kick prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        64,
    );
    let mut outputs = vec![vec![vec![0.0; 64]; 2]];

    let allocation_count = count_current_thread_allocations(|| {
        processor.note_on(36, 100);
        assert_eq!(processor.render_root_outputs(&mut outputs), 64);
    });

    assert_eq!(allocation_count, 0);
    assert!(outputs[0][0].iter().any(|sample| sample.abs() > 0.001));
    assert_eq!(outputs[0][0], outputs[0][1]);
}

#[test]
fn lfo_control_mixer_and_gain_render_without_allocation() {
    let patch = load_kernel_patch_str(include_str!(
        "../../../../examples/patches/control-mixer-modulation.yaml"
    ))
    .expect("modulation example loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 128,
        duration_frames: 128,
    };
    let prepared = prepare_kernel_patch(&patch, &settings).expect("modulation example prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        128,
    );
    let mut outputs = vec![vec![vec![0.0; 128]]];

    let allocation_count = count_current_thread_allocations(|| {
        assert_eq!(processor.render_root_outputs(&mut outputs), 128);
    });

    assert_eq!(allocation_count, 0);
    assert_eq!(outputs[0][0][0], -0.5);
}

#[test]
fn feedback_delay_render_and_reset_use_only_prepared_storage() {
    let patch = load_kernel_patch_str(include_str!(
        "../../../../examples/patches/delayed-feedback.yaml"
    ))
    .expect("feedback example loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 128,
        duration_frames: 256,
    };
    let buses = HostBuses::new()
        .with_input("source", 1)
        .with_output("master", 1);
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("feedback example prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        128,
    );
    let mut inputs = vec![vec![vec![0.0; 128]]];
    let mut outputs = vec![vec![vec![0.0; 128]]];
    inputs[0][0][0] = 1.0;

    let allocation_count = count_current_thread_allocations(|| {
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 128);
        inputs[0][0][0] = 0.0;
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 128);
        assert_eq!(outputs[0][0][0], 0.5);
        processor.reset();
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 128);
    });

    assert_eq!(allocation_count, 0);
    assert!(outputs[0][0].iter().all(|sample| *sample == 0.0));
}

#[test]
fn kernel_stereo_dynamics_render_and_reset_without_allocation() {
    let patch = load_kernel_patch_str(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 2, maps_to: dynamics.audio_in }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: dynamics.audio_out }
modules:
  - { id: dynamics, type: dynamics-processor, static: { channels: 2 } }
connections: []
"#,
    )
    .expect("dynamics patch loads");
    let settings = RenderSettings {
        sample_rate_hz: 1_000,
        block_size_frames: 16,
        duration_frames: 16,
    };
    let buses = HostBuses::new()
        .with_input("source", 2)
        .with_output("master", 2);
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("dynamics patch prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        1_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        16,
    );
    let inputs = vec![vec![vec![0.8; 16], vec![-0.4; 16]]];
    let mut outputs = vec![vec![vec![0.0; 16], vec![0.0; 16]]];
    let mut first_sample = 0.0;

    let allocations = count_current_thread_allocations(|| {
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 16);
        first_sample = outputs[0][0][0];
        processor.reset();
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 16);
    });

    assert_eq!(allocations, 0);
    assert_ne!(first_sample, 0.0);
    assert_eq!(outputs[0][0][0], first_sample);
    assert_ne!(outputs[0][0][0], outputs[0][1][0]);
}

#[test]
fn kernel_slew_render_and_reset_use_only_prepared_storage() {
    let patch = load_kernel_patch_str(
        r#"
ports:
  - { name: target, direction: input, signal: control, channels: 1, maps_to: glide.value }
  - { name: gate, direction: input, signal: control, channels: 1, maps_to: glide.glide }
  - { name: master, direction: output, signal: control, channels: 1, maps_from: glide.value }
modules:
  - { id: glide, type: slew, defaults: { time_ms: 4 } }
connections: []
"#,
    )
    .expect("slew patch loads");
    let settings = RenderSettings {
        sample_rate_hz: 1_000,
        block_size_frames: 4,
        duration_frames: 4,
    };
    let buses = HostBuses::new()
        .with_input("target", 1)
        .with_input("gate", 1)
        .with_output("master", 1);
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("slew patch prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        1_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        4,
    );
    let inputs = vec![vec![vec![1.0; 4]], vec![vec![1.0; 4]]];
    let mut outputs = vec![vec![vec![0.0; 4]]];

    let allocations = count_current_thread_allocations(|| {
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 4);
        assert_eq!(outputs[0][0], [0.25, 0.4375, 0.578125, 0.68359375]);
        processor.reset();
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 4);
    });

    assert_eq!(allocations, 0);
    assert_eq!(outputs[0][0], [0.25, 0.4375, 0.578125, 0.68359375]);
}

#[test]
fn stereo_saturator_uses_channel_spans_without_realtime_allocation() {
    let yaml = r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 2, maps_to: sat.audio_in }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: sat.audio_out }
modules:
  - { id: sat, type: saturator, static: { channels: 2 }, defaults: { bias: 0.5, curve_select: 0.25 } }
connections: []
"#;
    let patch = load_kernel_patch_str(yaml).expect("stereo saturator parses");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 4,
        duration_frames: 4,
    };
    let buses = HostBuses::new()
        .with_input("source", 2)
        .with_output("master", 2);
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("stereo saturator prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        4,
    );
    let inputs = vec![vec![vec![0.25; 4], vec![-0.5; 4]]];
    let mut outputs = vec![vec![vec![0.0; 4], vec![0.0; 4]]];
    let allocations = count_current_thread_allocations(|| {
        assert_eq!(processor.render_root_buses(&inputs, &mut outputs), 4);
    });
    assert_eq!(allocations, 0);
    assert_eq!(outputs[0][0], [0.25; 4]);
    assert_eq!(outputs[0][1], [-0.5; 4]);
}

#[test]
fn full_capacity_poly_stealing_and_rejection_render_without_allocation() {
    for (allocation, expected_notes) in [
        (crate::kernel::POLY_ALLOCATION_OLDEST_STEAL, [67, 64]),
        (crate::kernel::POLY_ALLOCATION_REJECT_NEW, [60, 64]),
    ] {
        let mut processor = prepared_constant_poly(allocation, false);
        let mut outputs = vec![vec![vec![0.0; 64]]; 2];

        let allocation_count = count_current_thread_allocations(|| {
            processor.note_on(60, 100);
            processor.note_on(64, 100);
            assert_eq!(processor.render_root_outputs(&mut outputs), 64);
            processor.note_on(67, 100);
            assert_eq!(processor.render_root_outputs(&mut outputs), 64);
        });
        assert_eq!(allocation_count, 0, "allocation policy: {allocation}");
        assert!(outputs[0][0].iter().all(|sample| *sample == 0.5));
        assert_eq!(outputs[0], outputs[1]);
        let region = &processor.prepared_poly_runtime_regions()[0];
        assert_eq!(region.active_voice_count(), 2);
        assert_eq!(
            [region.voice_note(0).unwrap(), region.voice_note(1).unwrap()],
            expected_notes,
            "allocation policy: {allocation}"
        );
    }
}

/// First eight xorshift32 samples of `noise` channel 0 with [`NOISE_SEED`],
/// computed independently of the engine.
const NOISE_SEED_CHANNEL_0: [f32; 8] = [
    -0.845_128_1,
    -0.135_759_35,
    0.871_299_74,
    0.559_201,
    0.746_917_25,
    0.029_578_447,
    -0.539_978_4,
    0.344_997_64,
];
/// Channel 1 of the same module, whose generator is seeded one higher.
const NOISE_SEED_CHANNEL_1: [f32; 8] = [
    -0.845_002_23,
    -0.167_254_21,
    -0.107_104_18,
    0.670_119_9,
    -0.364_138_13,
    0.372_265_1,
    -0.755_255,
    0.420_470_83,
];
const NOISE_SEED: u32 = 1234;
const CHARACTERIZATION_BLOCK_FRAMES: usize = 4;

fn characterization_processor(yaml: &str) -> RealtimeGraphProcessor {
    let patch = load_kernel_patch_str(yaml).expect("characterization patch loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: CHARACTERIZATION_BLOCK_FRAMES as u32,
        duration_frames: CHARACTERIZATION_BLOCK_FRAMES as u64,
    };
    let prepared =
        prepare_kernel_patch(&patch, &settings).expect("characterization patch prepares");
    RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        CHARACTERIZATION_BLOCK_FRAMES,
    )
}

#[test]
fn stereo_noise_renders_seeded_channels_and_resets_without_realtime_allocation() {
    let mut processor = characterization_processor(&format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 2, maps_from: source.audio }}
modules:
  - {{ id: source, type: noise, static: {{ channels: 2, seed: {NOISE_SEED} }} }}
connections: []
"#
    ));
    let mut outputs = vec![vec![vec![0.0; CHARACTERIZATION_BLOCK_FRAMES]; 2]];
    let (first_0, second_0) = NOISE_SEED_CHANNEL_0.split_at(CHARACTERIZATION_BLOCK_FRAMES);
    let (first_1, second_1) = NOISE_SEED_CHANNEL_1.split_at(CHARACTERIZATION_BLOCK_FRAMES);

    let allocations = count_current_thread_allocations(|| {
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], first_0);
        assert_eq!(outputs[0][1], first_1);
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], second_0, "state continues across blocks");
        assert_eq!(outputs[0][1], second_1, "state continues across blocks");
        processor.reset();
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], first_0, "reset restores the static seed");
        assert_eq!(outputs[0][1], first_1, "reset restores the static seed");
    });

    assert_eq!(allocations, 0);
}

#[test]
fn stolen_poly_noise_voice_restarts_its_seeded_sequence_without_realtime_allocation() {
    let mut processor = characterization_processor(&format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: voices.audio }}
module_definitions:
  - type: noise_voice
    ports:
      - {{ name: audio, direction: output, signal: audio, channels: 1, maps_from: source.audio }}
    modules:
      - {{ id: source, type: noise, static: {{ seed: {NOISE_SEED} }} }}
    connections: []
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: voices, type: poly, static: {{ definition: noise_voice, max_voices: 1, allocation: {} }} }}
connections:
  - {{ from: midi.events, to: voices.notes }}
"#,
        crate::kernel::POLY_ALLOCATION_OLDEST_STEAL
    ));
    let mut outputs = vec![vec![vec![0.0; CHARACTERIZATION_BLOCK_FRAMES]]];
    let (first, second) = NOISE_SEED_CHANNEL_0.split_at(CHARACTERIZATION_BLOCK_FRAMES);

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], first);
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], second, "a held voice keeps its noise state");
        processor.note_on(64, 100);
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], first, "a stolen voice restarts at its seed");
    });

    assert_eq!(allocations, 0);
}

#[test]
fn poly_saturator_child_renders_driven_signed_output_without_realtime_allocation() {
    // -0.25 driven by 6 dB (0.125 of the 48 dB range) with zero bias into tanh.
    const EXPECTED: f32 = -0.461_185_16;
    let mut processor = characterization_processor(&format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: voices.audio }}
module_definitions:
  - type: saturated_voice
    ports:
      - {{ name: audio, direction: output, signal: audio, channels: 1, maps_from: sat.audio_out }}
    modules:
      - {{ id: source, type: control_to_audio, defaults: {{ in: -0.25 }} }}
      - {{ id: sat, type: saturator, defaults: {{ drive: 0.125, bias: 0.5, curve_select: 0.0 }} }}
    connections:
      - {{ from: source.out, to: sat.audio_in }}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: voices, type: poly, static: {{ definition: saturated_voice, max_voices: 1, allocation: {} }} }}
connections:
  - {{ from: midi.events, to: voices.notes }}
"#,
        crate::kernel::POLY_ALLOCATION_REJECT_NEW
    ));
    let mut outputs = vec![vec![vec![0.0; CHARACTERIZATION_BLOCK_FRAMES]]];

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        processor.render_root_outputs(&mut outputs);
    });

    assert_eq!(allocations, 0);
    for sample in &outputs[0][0] {
        assert!(
            (sample - EXPECTED).abs() < 1e-6,
            "sample {sample} versus {EXPECTED}"
        );
    }
}

/// Two blocks of exactly representable samples shared by the pass-through
/// characterization tests below.
const PROBE_LEFT: [f32; CHARACTERIZATION_BLOCK_FRAMES] = [0.5, -0.25, 1.0, -1.0];
const PROBE_RIGHT: [f32; CHARACTERIZATION_BLOCK_FRAMES] = [-0.125, 0.75, -0.5, 0.25];

/// Render one block through the root buses, asserting it allocates nothing.
fn render_characterization_buses(
    yaml: &str,
    inputs: &[(&str, &[[f32; CHARACTERIZATION_BLOCK_FRAMES]])],
    output_channels: usize,
) -> Vec<Vec<f32>> {
    let patch = load_kernel_patch_str(yaml).expect("characterization patch loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: CHARACTERIZATION_BLOCK_FRAMES as u32,
        duration_frames: CHARACTERIZATION_BLOCK_FRAMES as u64,
    };
    let buses = inputs.iter().fold(
        HostBuses::new().with_output("master", output_channels),
        |buses, (name, channels)| buses.with_input(*name, channels.len()),
    );
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("characterization patch prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        CHARACTERIZATION_BLOCK_FRAMES,
    );
    let inputs: Vec<Vec<Vec<f32>>> = inputs
        .iter()
        .map(|(_, channels)| channels.iter().map(|channel| channel.to_vec()).collect())
        .collect();
    let mut outputs = vec![vec![
        vec![0.0; CHARACTERIZATION_BLOCK_FRAMES];
        output_channels
    ]];

    let allocations = count_current_thread_allocations(|| {
        processor.render_root_buses(&inputs, &mut outputs);
    });

    assert_eq!(allocations, 0);
    outputs.remove(0)
}

#[test]
fn stereo_gain_scales_every_channel_by_its_one_control_without_realtime_allocation() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 2, maps_to: vca.audio_in }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: vca.audio_out }
modules:
  - { id: vca, type: gain, static: { channels: 2 }, defaults: { gain: 0.5 } }
connections: []
"#,
        &[("source", &[PROBE_LEFT, PROBE_RIGHT])],
        2,
    );

    assert_eq!(outputs[0], [0.25, -0.125, 0.5, -0.5]);
    assert_eq!(outputs[1], [-0.0625, 0.375, -0.25, 0.125]);
}

#[test]
fn stereo_multiply_pairs_each_channel_with_its_own_gain_without_realtime_allocation() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 2, maps_to: ring.audio_in }
  - { name: modulator, direction: input, signal: audio, channels: 2, maps_to: ring.gain }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: ring.audio_out }
modules:
  - { id: ring, type: multiply, static: { channels: 2 } }
connections: []
"#,
        &[
            ("source", &[PROBE_LEFT, PROBE_RIGHT]),
            ("modulator", &[[-2.0; 4], [4.0; 4]]),
        ],
        2,
    );

    assert_eq!(outputs[0], [-1.0, 0.5, -2.0, 2.0]);
    assert_eq!(outputs[1], [-0.5, 3.0, -2.0, 1.0]);
}

#[test]
fn stereo_audio_mixer_sums_its_cables_per_channel_without_realtime_allocation() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: first, direction: input, signal: audio, channels: 2, maps_to: first_vca.audio_in }
  - { name: second, direction: input, signal: audio, channels: 2, maps_to: second_vca.audio_in }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: sum.mix }
modules:
  - { id: first_vca, type: gain, static: { channels: 2 } }
  - { id: second_vca, type: gain, static: { channels: 2 } }
  - { id: sum, type: audio_mixer, static: { channels: 2 } }
connections:
  - { from: first_vca.audio_out, to: sum.inputs }
  - { from: second_vca.audio_out, to: sum.inputs }
"#,
        &[
            ("first", &[PROBE_LEFT, PROBE_RIGHT]),
            ("second", &[[-0.5; 4], [0.25; 4]]),
        ],
        2,
    );

    assert_eq!(outputs[0], [0.0, -0.75, 0.5, -1.5]);
    assert_eq!(outputs[1], [0.125, 1.0, -0.25, 0.5]);
}

#[test]
fn stereo_control_mixer_sums_its_cables_per_channel_without_realtime_allocation() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: first, direction: input, signal: control, channels: 2, maps_to: sum.inputs }
  - { name: second, direction: input, signal: control, channels: 2, maps_to: offset.inputs }
  - { name: master, direction: output, signal: control, channels: 2, maps_from: sum.sum }
modules:
  - { id: offset, type: control_mixer, static: { channels: 2 } }
  - { id: sum, type: control_mixer, static: { channels: 2 } }
connections:
  - { from: offset.sum, to: sum.inputs }
"#,
        &[
            ("first", &[PROBE_LEFT, PROBE_RIGHT]),
            (
                "second",
                &[[0.25, 0.25, -0.5, 0.125], [0.5, -0.25, -0.25, 0.75]],
            ),
        ],
        2,
    );

    assert_eq!(
        outputs[0],
        [0.75, 0.0, 0.5, -0.875],
        "left is the sample-wise signed sum of both cables' left channels"
    );
    assert_eq!(
        outputs[1],
        [0.375, 0.5, -0.75, 1.0],
        "right is the sample-wise signed sum of both cables' right channels"
    );
}

#[test]
fn stereo_control_to_audio_promotes_each_signed_channel_without_realtime_allocation() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: control, channels: 2, maps_to: promote.in }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: promote.out }
modules:
  - { id: promote, type: control_to_audio, static: { channels: 2 } }
connections: []
"#,
        &[("source", &[PROBE_LEFT, PROBE_RIGHT])],
        2,
    );

    assert_eq!(outputs[0], PROBE_LEFT);
    assert_eq!(outputs[1], PROBE_RIGHT);
}

#[test]
fn curve_mapper_shapes_scales_and_offsets_without_realtime_allocation() {
    let outputs = render_characterization_buses(
        r#"
ports:
  - { name: source, direction: input, signal: control, channels: 1, maps_to: shape.value }
  - { name: master, direction: output, signal: control, channels: 1, maps_from: shape.value }
modules:
  - { id: shape, type: curve_mapper, static: { curve: exponential }, defaults: { scale: -2.0, offset: 0.25 } }
connections: []
"#,
        &[("source", &[[0.5, 1.0, 0.0, 0.25]])],
        1,
    );

    assert_eq!(outputs[0], [-0.25, -1.75, 0.25, 0.125]);
}

#[test]
fn stereo_compensation_delay_delays_and_resets_without_realtime_allocation() {
    let patch = load_kernel_patch_str(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 2, maps_to: delay.audio_in }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: delay.audio_out }
modules:
  - { id: delay, type: compensation_delay, static: { channels: 2, delay_samples: 6 } }
connections: []
"#,
    )
    .expect("compensation delay patch loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: CHARACTERIZATION_BLOCK_FRAMES as u32,
        duration_frames: CHARACTERIZATION_BLOCK_FRAMES as u64,
    };
    let buses = HostBuses::new()
        .with_input("source", 2)
        .with_output("master", 2);
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("compensation delay patch prepares");
    let mut processor = RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        CHARACTERIZATION_BLOCK_FRAMES,
    );
    let inputs = vec![vec![PROBE_LEFT.to_vec(), PROBE_RIGHT.to_vec()]];
    let mut outputs = vec![vec![vec![1.0; CHARACTERIZATION_BLOCK_FRAMES]; 2]];
    let silent = [0.0; CHARACTERIZATION_BLOCK_FRAMES];

    let allocations = count_current_thread_allocations(|| {
        processor.render_root_buses(&inputs, &mut outputs);
        assert_eq!(outputs[0], [silent, silent]);
        processor.render_root_buses(&inputs, &mut outputs);
        assert_eq!(outputs[0][0], [0.0, 0.0, 0.5, -0.25]);
        assert_eq!(outputs[0][1], [0.0, 0.0, -0.125, 0.75]);
        processor.reset();
        processor.render_root_buses(&inputs, &mut outputs);
        assert_eq!(outputs[0], [silent, silent], "reset clears the delay line");
    });

    assert_eq!(allocations, 0);
}

#[test]
fn stolen_poly_compensation_delay_voice_restarts_empty_without_realtime_allocation() {
    let mut processor = characterization_processor(&format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: voices.audio }}
module_definitions:
  - type: delayed_voice
    ports:
      - {{ name: audio, direction: output, signal: audio, channels: 1, maps_from: delay.audio_out }}
    modules:
      - {{ id: source, type: control_to_audio, defaults: {{ in: -0.25 }} }}
      - {{ id: delay, type: compensation_delay, static: {{ delay_samples: 2 }} }}
    connections:
      - {{ from: source.out, to: delay.audio_in }}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: voices, type: poly, static: {{ definition: delayed_voice, max_voices: 1, allocation: {} }} }}
connections:
  - {{ from: midi.events, to: voices.notes }}
"#,
        crate::kernel::POLY_ALLOCATION_OLDEST_STEAL
    ));
    let mut outputs = vec![vec![vec![0.0; CHARACTERIZATION_BLOCK_FRAMES]]];
    let arriving = [0.0, 0.0, -0.25, -0.25];

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], arriving);
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], [-0.25; 4], "a held voice keeps its delay");
        processor.note_on(64, 100);
        processor.render_root_outputs(&mut outputs);
        assert_eq!(outputs[0][0], arriving, "a stolen voice restarts empty");
    });

    assert_eq!(allocations, 0);
}

/// Frames per block for the root-graph probes below, rendered twice each.
const PROBE_BLOCK_FRAMES: usize = CHARACTERIZATION_BLOCK_FRAMES;
/// Frames per block for the poly probes; long enough for a reverb reflection.
const VOICE_PROBE_FRAMES: usize = 16;
const PROBE_SIGNAL: [f32; 2 * PROBE_BLOCK_FRAMES] =
    [0.5, -0.25, 1.0, -1.0, -0.5, 0.75, -0.125, 0.25];

fn probe_processor(
    patch: &str,
    sample_rate_hz: u32,
    block_frames: usize,
    inputs: &[&str],
    outputs: &[&str],
) -> RealtimeGraphProcessor {
    let patch = load_kernel_patch_str(patch).expect("probe patch loads");
    let settings = RenderSettings {
        sample_rate_hz,
        block_size_frames: block_frames as u32,
        duration_frames: block_frames as u64,
    };
    let buses = inputs
        .iter()
        .fold(HostBuses::new(), |buses, name| buses.with_input(*name, 1));
    let buses = outputs
        .iter()
        .fold(buses, |buses, name| buses.with_output(*name, 1));
    let prepared =
        prepare_kernel_graph_with_buses(patch.root(), patch.registry(), &settings, &buses)
            .expect("probe patch prepares");
    RealtimeGraphProcessor::polyphonic_with_compiled_patch_and_sampler_assets_and_max_block_size(
        prepared.graph().clone(),
        prepared.compiled_patch().clone(),
        sample_rate_hz as f32,
        &PreparedSamplerAssets::empty(),
        &VoiceAllocation::default(),
        block_frames,
    )
}

/// Render two blocks, reset, and require the same two blocks again, all without
/// allocating. Returns one concatenated signal per output.
fn probe_two_blocks(
    patch: &str,
    sample_rate_hz: u32,
    block_frames: usize,
    input: Option<(&str, &[f32])>,
    outputs: &[&str],
) -> Vec<Vec<f32>> {
    let names: Vec<&str> = input.iter().map(|(name, _)| *name).collect();
    let mut processor = probe_processor(patch, sample_rate_hz, block_frames, &names, outputs);
    let blocks: Vec<Vec<Vec<Vec<f32>>>> = (0..2)
        .map(|block| {
            input
                .iter()
                .map(|(_, samples)| {
                    vec![samples[block * block_frames..(block + 1) * block_frames].to_vec()]
                })
                .collect()
        })
        .collect();
    let mut rendered: Vec<Vec<Vec<f32>>> = vec![vec![vec![0.0; block_frames]]; outputs.len()];
    let mut first = vec![vec![0.0; 2 * block_frames]; outputs.len()];
    let mut again = first.clone();

    let allocations = count_current_thread_allocations(|| {
        for target in [&mut first, &mut again] {
            for (block, buses) in blocks.iter().enumerate() {
                processor.render_root_buses(buses, &mut rendered);
                for (signal, bus) in target.iter_mut().zip(&rendered) {
                    signal[block * block_frames..(block + 1) * block_frames]
                        .copy_from_slice(&bus[0]);
                }
            }
            processor.reset();
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(first, again, "reset restores the initial state");
    first
}

fn assert_signal(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (index, (actual_sample, expected_sample)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (actual_sample - expected_sample).abs() < 1e-5,
            "sample {index}: actual {actual:?} expected {expected:?}"
        );
    }
}

/// Hold one poly voice for two blocks, steal it, and return all three blocks.
/// `voice` is the module and connection section of a definition whose `tail`
/// port feeds the voice's audio output.
fn held_then_stolen_voice(
    sample_rate_hz: u32,
    tail: &str,
    voice: &str,
) -> [[f32; VOICE_PROBE_FRAMES]; 3] {
    let patch = format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: voices.audio }}
module_definitions:
  - type: probe_voice
    ports:
      - {{ name: audio, direction: output, signal: audio, channels: 1, maps_from: {tail} }}
{voice}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: voices, type: poly, static: {{ definition: probe_voice, max_voices: 1, allocation: {} }} }}
connections:
  - {{ from: midi.events, to: voices.notes }}
"#,
        crate::kernel::POLY_ALLOCATION_OLDEST_STEAL
    );
    let patch = load_kernel_patch_str(&patch).expect("voice probe patch loads");
    let settings = RenderSettings {
        sample_rate_hz,
        block_size_frames: VOICE_PROBE_FRAMES as u32,
        duration_frames: VOICE_PROBE_FRAMES as u64,
    };
    let prepared = prepare_kernel_patch(&patch, &settings).expect("voice probe patch prepares");
    let mut processor = RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        sample_rate_hz as f32,
        &PreparedSamplerAssets::empty(),
        VOICE_PROBE_FRAMES,
    );
    let mut outputs = vec![vec![vec![0.0; VOICE_PROBE_FRAMES]]];
    let mut blocks = [[0.0; VOICE_PROBE_FRAMES]; 3];

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        processor.render_root_outputs(&mut outputs);
        blocks[0].copy_from_slice(&outputs[0][0]);
        processor.render_root_outputs(&mut outputs);
        blocks[1].copy_from_slice(&outputs[0][0]);
        processor.note_on(64, 100);
        processor.render_root_outputs(&mut outputs);
        blocks[2].copy_from_slice(&outputs[0][0]);
    });

    assert_eq!(allocations, 0);
    blocks
}

fn assert_stolen_voice_restarts(sample_rate_hz: u32, tail: &str, voice: &str) {
    let [first, held, stolen] = held_then_stolen_voice(sample_rate_hz, tail, voice);
    assert!(
        first.iter().any(|sample| *sample != 0.0),
        "the probe voice must be audible"
    );
    assert_ne!(held, first, "a held voice keeps its state");
    assert_eq!(stolen, first, "a stolen voice restarts");
}

/// Voice body that feeds a constant -0.25 audio signal into `probe.audio_in`.
fn audio_voice(probe: &str) -> String {
    format!(
        r#"    modules:
      - {{ id: source, type: control_to_audio, defaults: {{ in: -0.25 }} }}
      - {probe}
    connections:
      - {{ from: source.out, to: probe.audio_in }}"#
    )
}

#[test]
fn oscillator_renders_signed_saw_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio }
modules:
  - { id: probe, type: oscillator }
connections: []
"#,
        3_520,
        PROBE_BLOCK_FRAMES,
        None,
        &["master"],
    );

    assert_signal(
        &outputs[0],
        &[-1.0, -0.875, -0.75, -0.625, -0.5, -0.375, -0.25, -0.125],
    );
}

#[test]
fn stolen_poly_oscillator_voice_restarts_its_cycle_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        14_080,
        "probe.audio",
        r#"    modules:
      - { id: probe, type: oscillator }
    connections: []"#,
    );
}

#[test]
fn stolen_free_running_oscillator_voice_keeps_its_phase_without_realtime_allocation() {
    // A sixteen-frame block at 1/64 of a cycle per frame covers a quarter cycle.
    let blocks = held_then_stolen_voice(
        14_080,
        "probe.audio",
        r#"    modules:
      - { id: probe, type: oscillator, static: { phase_mode: free } }
    connections: []"#,
    );

    for (block, samples) in blocks.iter().enumerate() {
        let expected: Vec<f32> = (0..VOICE_PROBE_FRAMES)
            .map(|frame| (block * VOICE_PROBE_FRAMES + frame) as f32 / 32.0 - 1.0)
            .collect();
        assert_signal(samples, &expected);
    }
}

#[test]
fn lfo_renders_unipolar_sine_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: master, direction: output, signal: control, channels: 1, maps_from: probe.value }
modules:
  - { id: probe, type: lfo }
connections: []
"#,
        16,
        PROBE_BLOCK_FRAMES,
        None,
        &["master"],
    );

    let expected: Vec<f32> = (0..8)
        .map(|frame| 0.5 + 0.5 * (frame as f32 / 16.0 * std::f32::consts::TAU).sin())
        .collect();
    assert_signal(&outputs[0], &expected);
}

#[test]
fn stolen_poly_lfo_voice_restarts_its_cycle_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        64,
        "promote.out",
        r#"    modules:
      - { id: probe, type: lfo }
      - { id: promote, type: control_to_audio }
    connections:
      - { from: probe.value, to: promote.in }"#,
    );
}

#[test]
fn slew_glides_toward_a_signed_target_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: control, channels: 1, maps_to: probe.value }
  - { name: master, direction: output, signal: control, channels: 1, maps_from: probe.value }
modules:
  - { id: probe, type: slew, defaults: { glide: 1.0, time_ms: 4.0 } }
connections: []
"#,
        1_000,
        PROBE_BLOCK_FRAMES,
        Some(("source", &[-1.0; 8])),
        &["master"],
    );

    let expected: Vec<f32> = (1..=8).map(|step| 0.75_f32.powi(step) - 1.0).collect();
    assert_signal(&outputs[0], &expected);
}

#[test]
fn stolen_poly_slew_voice_restarts_from_zero_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        1_000,
        "promote.out",
        r#"    modules:
      - { id: source, type: control_mixer }
      - { id: probe, type: slew, defaults: { glide: 1.0, time_ms: 100.0 } }
      - { id: promote, type: control_to_audio }
      - { id: level, type: curve_mapper, defaults: { scale: 0.0, offset: -0.25 } }
    connections:
      - { from: level.value, to: probe.value }
      - { from: probe.value, to: promote.in }"#,
    );
}

/// The expected values come from `tanh` of the input through the bilinear
/// one-pole low-pass `(1 + z^-1) w / ((1 + w) - (1 - w) z^-1)`, four times, with
/// `w = tan(pi * 728 / 48000)`.
#[test]
fn filter_renders_signed_ladder_output_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }
modules:
  - { id: probe, type: filter, defaults: { cutoff: 0.520412 } }
connections: []
"#,
        48_000,
        PROBE_BLOCK_FRAMES,
        Some(("source", &PROBE_SIGNAL)),
        &["master"],
    );

    assert_signal(
        &outputs[0],
        &[
            1.98527e-06,
            1.41069e-05,
            5.24235e-05,
            1.38077e-04,
            2.85507e-04,
            4.88612e-04,
            7.28831e-04,
            9.95213e-04,
        ],
    );
}

/// A feedback comb delaying by four samples: the probe signal returns from
/// frame 4, and its feedback would first be heard at frame 8.
const COMB_FOUR_SAMPLE_RESPONSE: [f32; 8] = [0.0, 0.0, 0.0, 0.0, 0.5, -0.25, 1.0, -1.0];
/// A quarter of each rate on the shared cutoff curve (1 kHz and 250 Hz), so
/// both delays are four samples: the first shortens the prepared delay, the
/// second lengthens it. The controls are ln(hz / 20) / ln(1000).
const COMB_SHORTENING_RATE_HZ: u32 = 4_000;
const COMB_SHORTENING_CUTOFF: f32 = 0.566_323_34;
const COMB_LENGTHENING_RATE_HZ: u32 = 1_000;
const COMB_LENGTHENING_CUTOFF: f32 = 0.365_636_67;

/// At 4 kHz the period of 400 Hz is ten samples.
#[test]
fn an_unset_filter_cutoff_is_four_hundred_hertz() {
    const PERIOD: usize = 10;
    let mut impulse = [0.0; 2 * PROBE_BLOCK_FRAMES];
    impulse[0] = 1.0;

    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }
modules:
  - { id: probe, type: filter, static: { algorithm: comb } }
connections: []
"#,
        4_000,
        PROBE_BLOCK_FRAMES,
        Some(("source", &impulse)),
        &["master"],
    );

    for (frame, sample) in outputs[0].iter().enumerate() {
        let expected = if frame == PERIOD { 1.0 } else { 0.0 };
        assert!(
            (sample - expected).abs() < 1e-4,
            "because the impulse returns after one period of 400 Hz: frame {frame} was {sample}"
        );
    }
}

#[test]
fn every_filter_construction_renders_its_own_signed_response_without_realtime_allocation() {
    for (statics, sample_rate_hz, cutoff, expected) in [
        (
            "algorithm: biquad, mode: lowpass",
            1_000,
            0.520_412,
            [
                0.4964205,
                -0.24012896,
                0.9789036,
                -0.9600791,
                -0.55153996,
                0.8012655,
                -0.17602661,
                0.3024541,
            ],
        ),
        (
            "algorithm: biquad, mode: highpass",
            1_000,
            0.520_412,
            [
                0.0004902699,
                -0.0021982335,
                0.00583755,
                -0.012595754,
                0.021672396,
                -0.02981647,
                0.035659313,
                -0.040064424,
            ],
        ),
        (
            "algorithm: biquad, mode: peaking",
            1_000,
            0.520_412,
            [
                0.51157606,
                -0.2788584,
                1.0575492,
                -1.1032878,
                -0.3862513,
                0.66678745,
                -0.063874185,
                0.19955689,
            ],
        ),
        (
            "algorithm: comb",
            COMB_SHORTENING_RATE_HZ,
            COMB_SHORTENING_CUTOFF,
            COMB_FOUR_SAMPLE_RESPONSE,
        ),
        (
            "algorithm: comb",
            COMB_LENGTHENING_RATE_HZ,
            COMB_LENGTHENING_CUTOFF,
            COMB_FOUR_SAMPLE_RESPONSE,
        ),
    ] {
        let patch = format!(
            r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: probe, type: filter, static: {{ {statics} }}, defaults: {{ cutoff: {cutoff}, resonance: 0.5, gain: 1.0 }} }}
connections: []
"#
        );
        let outputs = probe_two_blocks(
            &patch,
            sample_rate_hz,
            PROBE_BLOCK_FRAMES,
            Some(("source", &PROBE_SIGNAL)),
            &["master"],
        );

        assert_signal(&outputs[0], &expected);
    }
}

#[test]
fn stolen_poly_filter_voice_restarts_empty_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        48_000,
        "probe.audio_out",
        &audio_voice("{ id: probe, type: filter }"),
    );
}

#[test]
fn dynamics_processor_compresses_signed_samples_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }
modules:
  - { id: probe, type: dynamics-processor }
connections: []
"#,
        1_000,
        PROBE_BLOCK_FRAMES,
        Some(("source", &PROBE_SIGNAL)),
        &["master"],
    );

    assert_signal(
        &outputs[0],
        &[
            0.006676499,
            -0.0034087086,
            0.00793627,
            -0.007933694,
            -0.0040506464,
            0.00613393,
            -0.0010605919,
            0.002187038,
        ],
    );
}

#[test]
fn stolen_poly_dynamics_voice_restarts_its_detector_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        1_000,
        "probe.audio_out",
        &audio_voice("{ id: probe, type: dynamics-processor }"),
    );
}

#[test]
fn envelope_follower_tracks_releases_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: master, direction: output, signal: control, channels: 1, maps_from: probe.value }
modules:
  - { id: probe, type: envelope_follower, defaults: { attack: 0.0, release: 1.0, amount: -0.5, offset: 1.0 } }
connections: []
"#,
        1_000,
        PROBE_BLOCK_FRAMES,
        Some(("source", &[-0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])),
        &["master"],
    );

    let expected: Vec<f32> = (0..8)
        .map(|frame| 1.0 - 0.25 * (-(frame as f32)).exp())
        .collect();
    assert_signal(&outputs[0], &expected);
}

#[test]
fn stolen_poly_envelope_follower_voice_restarts_from_zero_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        1_000,
        "promote.out",
        r#"    modules:
      - { id: source, type: control_to_audio, defaults: { in: -0.25 } }
      - { id: probe, type: envelope_follower, defaults: { attack: 20.0 } }
      - { id: promote, type: control_to_audio }
    connections:
      - { from: source.out, to: probe.audio_in }
      - { from: probe.value, to: promote.in }"#,
    );
}

#[test]
fn frequency_splitter_renders_signed_bands_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: low, direction: output, signal: audio, channels: 1, maps_from: probe.low }
  - { name: mid, direction: output, signal: audio, channels: 1, maps_from: probe.mid }
  - { name: high, direction: output, signal: audio, channels: 1, maps_from: probe.high }
modules:
  - { id: probe, type: frequency_splitter }
connections: []
"#,
        48_000,
        PROBE_BLOCK_FRAMES,
        Some(("source", &PROBE_SIGNAL)),
        &["low", "mid", "high"],
    );

    assert_signal(
        &outputs[0],
        &[
            0.00058871246,
            0.0037229597,
            0.012225238,
            0.02804544,
            0.048170734,
            0.06302868,
            0.065170944,
            0.05687128,
        ],
    );
    assert_signal(
        &outputs[1],
        &[
            0.029963678,
            0.06080424,
            0.014982768,
            -0.07302711,
            -0.24071726,
            -0.23838046,
            0.2713326,
            0.5183714,
        ],
    );
    assert_signal(
        &outputs[2],
        &[
            0.018101646,
            -0.10808013,
            0.29443976,
            -0.5340159,
            0.74016804,
            -0.6527533,
            0.06457473,
            0.56256247,
        ],
    );
}

#[test]
fn stolen_poly_frequency_splitter_voice_restarts_empty_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        48_000,
        "probe.low",
        &audio_voice("{ id: probe, type: frequency_splitter }"),
    );
}

#[test]
fn echo_repeats_signed_samples_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }
modules:
  - { id: probe, type: echo, static: { channels: 1 }, defaults: { time_left_ms: 0.0, time_right_ms: 0.0, wet: 0.5, dry: 0.25 } }
connections: []
"#,
        1_000,
        PROBE_BLOCK_FRAMES,
        Some(("source", &[-1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])),
        &["master"],
    );

    assert_signal(
        &outputs[0],
        &[
            -0.25,
            0.0,
            -0.5,
            0.0,
            -0.23919652,
            -0.010336619,
            -0.114876635,
            -0.009909236,
        ],
    );
}

#[test]
fn stolen_poly_echo_voice_restarts_empty_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        1_000,
        "probe.audio_out",
        &audio_voice(
            "{ id: probe, type: echo, static: { channels: 1 }, defaults: { time_left_ms: 0.0, time_right_ms: 0.0 } }",
        ),
    );
}

#[test]
fn reverb_renders_a_signed_tail_and_resets_without_realtime_allocation() {
    let mut impulse = [0.0; 2 * VOICE_PROBE_FRAMES];
    impulse[0] = -1.0;
    let outputs = probe_two_blocks(
        r#"
ports:
  - { name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }
modules:
  - { id: probe, type: reverb, static: { channels: 1 } }
connections: []
"#,
        1_000,
        VOICE_PROBE_FRAMES,
        Some(("source", &impulse)),
        &["master"],
    );

    assert_signal(
        &outputs[0],
        &[
            -0.5,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            -9.847842e-5,
            -0.0010658657,
            -0.00014870259,
            0.00015503321,
            0.0009359748,
            0.0037895911,
            0.0045345062,
            0.004432782,
            -1.0266201e-6,
            -0.0050119553,
            -0.013440016,
            -0.014447028,
            -0.016574074,
            -0.0045858617,
            0.006739257,
            0.009652442,
            0.023935974,
            0.012469363,
            0.010535209,
            -0.007845428,
            0.0004453768,
            0.026429068,
            0.009437459,
            0.001392373,
        ],
    );
}

#[test]
fn stolen_poly_reverb_voice_restarts_empty_without_realtime_allocation() {
    assert_stolen_voice_restarts(
        1_000,
        "probe.audio_out",
        &audio_voice("{ id: probe, type: reverb, static: { channels: 1 } }"),
    );
}

/// Rate at which one millisecond is one frame.
const EVENT_PROBE_RATE_HZ: u32 = 1_000;
const EVENT_BLOCK_FRAMES: usize = CHARACTERIZATION_BLOCK_FRAMES;

/// Prepare a patch whose samples load from `directory` and hand `assets` to the
/// kernel processor for kinds without a static resource.
fn event_processor(
    patch: &str,
    block_frames: usize,
    directory: &std::path::Path,
    assets: &PreparedSamplerAssets,
) -> RealtimeGraphProcessor {
    let patch = load_kernel_patch_str(patch).expect("event probe patch loads");
    let settings = RenderSettings {
        sample_rate_hz: EVENT_PROBE_RATE_HZ,
        block_size_frames: block_frames as u32,
        duration_frames: block_frames as u64,
    };
    let context = PreparationContext::new(directory, EVENT_PROBE_RATE_HZ);
    let prepared = prepare_kernel_patch_with_context(&patch, &settings, &context)
        .expect("event probe patch prepares");
    RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        EVENT_PROBE_RATE_HZ as f32,
        assets,
        block_frames,
    )
}

fn simple_event_processor(patch: &str) -> RealtimeGraphProcessor {
    event_processor(
        patch,
        EVENT_BLOCK_FRAMES,
        std::path::Path::new("."),
        &PreparedSamplerAssets::empty(),
    )
}

fn render_block(processor: &mut RealtimeGraphProcessor, outputs: &mut [Vec<Vec<f32>>]) {
    processor.render_root_outputs(outputs);
}

fn block_buses(outputs: usize, block_frames: usize) -> Vec<Vec<Vec<f32>>> {
    vec![vec![vec![0.0; block_frames]]; outputs]
}

/// A root patch in which MIDI events reach `modules`.
fn midi_patch(assets: &str, modules: &str, outputs: &[&str], connections: &str) -> String {
    let ports: String = outputs
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let signal = if source.ends_with(".audio") {
                "audio"
            } else {
                "control"
            };
            format!(
                "  - {{ name: out{index}, direction: output, signal: {signal}, channels: 1, maps_from: {source} }}\n"
            )
        })
        .collect();
    format!(
        "{assets}ports:\n{ports}modules:\n  - {{ id: midi, type: midi_input }}\n{modules}connections:\n{connections}"
    )
}

#[test]
fn midi_note_to_rate_holds_the_pitch_ratio_and_resets_without_realtime_allocation() {
    let mut processor = simple_event_processor(&midi_patch(
        "",
        "  - { id: probe, type: note_to_rate }\n",
        &["probe.rate"],
        "  - { from: midi.events, to: probe.events }\n",
    ));
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);

    let allocations = count_current_thread_allocations(|| {
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [1.0; 4]);
        processor.note_on(72, 100);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [2.0; 4]);
        processor.note_off(72);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [2.0; 4], "note off keeps the rate");
        processor.note_on_at(48, 100, 2);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [2.0, 2.0, 0.5, 0.5]);
        processor.reset();
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [1.0; 4], "reset restores unity");
    });

    assert_eq!(allocations, 0);
}

#[test]
fn event_filter_passes_only_its_note_to_an_impulse_without_realtime_allocation() {
    let mut processor = simple_event_processor(&midi_patch(
        "",
        "  - { id: only, type: event_filter, static: { note: 64 } }\n  - { id: probe, type: impulse }\n",
        &["probe.audio"],
        "  - { from: midi.events, to: only.events_in }\n  - { from: only.events_out, to: probe.trigger }\n",
    ));
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0; 4], "another note is filtered out");
        processor.note_on_at(64, 100, 1);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0, 1.0, 0.0, 0.0]);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0; 4]);
    });

    assert_eq!(allocations, 0);
}

#[test]
fn note_to_control_tracks_the_held_note_without_realtime_allocation() {
    let mut processor = simple_event_processor(&midi_patch(
        "",
        "  - { id: probe, type: note_to_control }\n  - { id: gated, type: impulse }\n",
        &[
            "probe.frequency",
            "probe.pitch_ratio",
            "probe.velocity",
            "probe.slide",
            "gated.audio",
        ],
        "  - { from: midi.events, to: probe.events }\n  - { from: probe.gate, to: gated.trigger }\n",
    ));
    let mut outputs = block_buses(5, EVENT_BLOCK_FRAMES);
    let ratio = |frequency: f32| frequency / crate::oscillator::OSCILLATOR_BASE_HZ;

    let allocations = count_current_thread_allocations(|| {
        render_block(&mut processor, &mut outputs);
        for control in &outputs[..4] {
            assert_eq!(control[0], [0.0; 4], "no note has played yet");
        }
        processor.note_on(69, 127);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [440.0; 4]);
        assert_eq!(outputs[1][0], [ratio(440.0); 4]);
        assert_eq!(outputs[2][0], [1.0; 4]);
        assert_eq!(outputs[3][0], [0.0; 4]);
        assert_eq!(outputs[4][0], [1.0, 0.0, 0.0, 0.0], "gate opens");
        processor.note_on(81, 127);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [880.0; 4]);
        assert_eq!(outputs[3][0], [1.0; 4], "an overlapping note slides");
        assert_eq!(outputs[4][0], [0.0; 4], "the gate stays open");
        processor.note_off(69);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [880.0; 4], "a released old note is ignored");
        processor.note_off(81);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [880.0; 4], "the release keeps its pitch");
        assert_eq!(
            outputs[1][0],
            [ratio(880.0); 4],
            "the release keeps its pitch"
        );
        assert_eq!(outputs[2][0], [1.0; 4], "the release keeps its velocity");
        assert_eq!(outputs[3][0], [0.0; 4], "a release does not slide");
        assert_eq!(outputs[4][0], [1.0, 0.0, 0.0, 0.0], "gate closes");
        processor.note_on(69, 127);
        processor.note_on(81, 127);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[3][0], [1.0; 4], "slides until the reset");
        processor.reset();
        render_block(&mut processor, &mut outputs);
        for control in &outputs[..4] {
            assert_eq!(control[0], [0.0; 4], "no note has played since the reset");
        }
        processor.note_on(81, 127);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[3][0], [0.0; 4], "reset closes the gate");
        assert_eq!(outputs[4][0], [1.0, 0.0, 0.0, 0.0]);
    });

    assert_eq!(allocations, 0);
}

#[test]
fn adsr_shapes_a_gate_and_resets_without_realtime_allocation() {
    let mut processor = simple_event_processor(&midi_patch(
        "",
        "  - { id: probe, type: adsr, defaults: { attack: 4.0, decay: 10.0, sustain: 0.5, release: 10.0 } }\n",
        &["probe.value"],
        "  - { from: midi.events, to: probe.gate }\n",
    ));
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);
    let mut blocks = [[0.0; EVENT_BLOCK_FRAMES]; 6];

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        for block in &mut blocks[0..3] {
            render_block(&mut processor, &mut outputs);
            block.copy_from_slice(&outputs[0][0]);
        }
        processor.note_off(60);
        render_block(&mut processor, &mut outputs);
        blocks[3].copy_from_slice(&outputs[0][0]);
        processor.reset();
        render_block(&mut processor, &mut outputs);
        blocks[4].copy_from_slice(&outputs[0][0]);
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        blocks[5].copy_from_slice(&outputs[0][0]);
    });

    assert_eq!(allocations, 0);
    assert_signal(&blocks[0], &[0.0, 0.25, 0.5, 0.75]);
    assert_signal(&blocks[1], &[1.0, 0.95, 0.9, 0.85]);
    assert_signal(&blocks[2], &[0.8, 0.75, 0.7, 0.65]);
    assert_signal(&blocks[3], &[0.65, 0.585, 0.52, 0.455]);
    assert_signal(&blocks[4], &[0.0; 4]);
    assert_eq!(blocks[5], blocks[0], "reset restarts the envelope");
}

#[test]
fn decay_falls_linearly_from_a_trigger_and_resets_without_realtime_allocation() {
    let mut processor = simple_event_processor(&midi_patch(
        "",
        "  - { id: probe, type: decay, static: { curve: linear }, defaults: { time_ms: 8.0 } }\n",
        &["probe.value"],
        "  - { from: midi.events, to: probe.trigger }\n",
    ));
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);

    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [1.0, 0.875, 0.75, 0.625]);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.5, 0.375, 0.25, 0.125]);
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [1.0, 0.875, 0.75, 0.625], "retrigger");
        processor.reset();
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0; 4], "reset silences the tail");
    });

    assert_eq!(allocations, 0);
}

/// Eight exactly representable negative PCM16 values.
const EVENT_SAMPLE: [f32; 8] = [
    -0.5, -0.4375, -0.375, -0.3125, -0.25, -0.1875, -0.125, -0.0625,
];

/// A directory holding `hit.wav`, and the same frames keyed for `module_id`.
fn sample_fixture(module_id: &str, frames: &[f32]) -> (tempfile::TempDir, PreparedSamplerAssets) {
    let directory = tempfile::tempdir().expect("owned sample root");
    crate::wav::write_wav_stereo_i16(
        std::fs::File::create(directory.path().join("hit.wav")).expect("sample file"),
        EVENT_PROBE_RATE_HZ,
        frames,
        frames,
    )
    .expect("sample written");
    let assets = PreparedSamplerAssets::from_samples_by_module(BTreeMap::from([(
        module_id.to_string(),
        LoadedSample::new(EVENT_PROBE_RATE_HZ, frames.to_vec()),
    )]));
    (directory, assets)
}

const SOURCE_DECLARATION: &str = "assets:\n  sample_sources:\n    - id: hit\n      path: hit.wav\n      regions: [{ id: body, start_frame: 0, end_frame: 8 }]\n      slices: [{ id: head, start_frame: 0, end_frame: 4 }, { id: tail, start_frame: 4, end_frame: 8 }]\n";

const SAMPLER_STATIC: &str = "static: { sample: { kind: sample, path: hit.wav } }";
const CONVOLUTION_STATIC: &str =
    "static: { impulse_response: { kind: impulse_response, path: hit.wav } }";

/// Play the sample from the start, retrigger it half way and reset it.
fn assert_sample_playback(processor: &mut RealtimeGraphProcessor, first: &[f32], second: &[f32]) {
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);
    let allocations = count_current_thread_allocations(|| {
        render_block(processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0; 4], "silent until triggered");
        processor.note_on(60, 100);
        render_block(processor, &mut outputs);
        assert_eq!(outputs[0][0], first);
        render_block(processor, &mut outputs);
        assert_eq!(outputs[0][0], second);
        render_block(processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0; 4]);
        processor.note_on(60, 100);
        render_block(processor, &mut outputs);
        assert_eq!(outputs[0][0], first, "retrigger restarts");
        processor.reset();
        render_block(processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0; 4], "reset stops playback");
    });
    assert_eq!(allocations, 0);
}

#[test]
fn sampler_plays_its_static_sample_without_realtime_allocation() {
    let (directory, _) = sample_fixture("probe", &EVENT_SAMPLE);
    let mut processor = event_processor(
        &midi_patch(
            "",
            &format!(
                "  - {{ id: probe, type: sampler, {SAMPLER_STATIC}, defaults: {{ rate: 1.0 }} }}\n"
            ),
            &["probe.audio"],
            "  - { from: midi.events, to: probe.trigger }\n",
        ),
        EVENT_BLOCK_FRAMES,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    );
    assert_sample_playback(&mut processor, &EVENT_SAMPLE[..4], &EVENT_SAMPLE[4..]);
}

#[test]
fn sample_player_plays_its_region_without_realtime_allocation() {
    let (directory, _) = sample_fixture("probe", &EVENT_SAMPLE);
    let mut processor = event_processor(
        &midi_patch(
            SOURCE_DECLARATION,
            "  - { id: probe, type: sample_player, static: { source: hit, region: body, channels: 1 } }\n",
            &["probe.audio"],
            "  - { from: midi.events, to: probe.trigger }\n",
        ),
        EVENT_BLOCK_FRAMES,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    );
    assert_sample_playback(&mut processor, &EVENT_SAMPLE[..4], &EVENT_SAMPLE[4..]);
}

#[test]
fn sample_slicer_plays_the_indexed_slice_without_realtime_allocation() {
    let (directory, _) = sample_fixture("probe", &EVENT_SAMPLE);
    let mut processor = event_processor(
        &midi_patch(
            SOURCE_DECLARATION,
            "  - { id: probe, type: sample_slicer, static: { source: hit, slice_table: hit, channels: 1 }, defaults: { slice_index: 1.0 } }\n",
            &["probe.audio"],
            "  - { from: midi.events, to: probe.trigger }\n",
        ),
        EVENT_BLOCK_FRAMES,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    );
    assert_sample_playback(&mut processor, &EVENT_SAMPLE[4..], &[0.0; 4]);
}

/// The partitioned convolution emits one partition after receiving one.
const CONVOLUTION_PROBE_FRAMES: usize = crate::convolution::Convolution::BLOCK_SIZE / 2;

/// A mono root patch that sends `source` through a convolution of `taps`.
fn root_convolution_processor(taps: &[f32]) -> RealtimeGraphProcessor {
    let (directory, _) = sample_fixture("probe", taps);
    let patch = load_kernel_patch_str(&format!(
        r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {{ id: probe, type: convolution, {CONVOLUTION_STATIC} }}
connections: []
"#
    ))
    .expect("convolution patch loads");
    let settings = RenderSettings {
        sample_rate_hz: EVENT_PROBE_RATE_HZ,
        block_size_frames: CONVOLUTION_PROBE_FRAMES as u32,
        duration_frames: CONVOLUTION_PROBE_FRAMES as u64,
    };
    let prepared = prepare_kernel_graph_with_buses_and_context(
        patch.root(),
        patch.registry(),
        &settings,
        &HostBuses::new()
            .with_input("source", 1)
            .with_output("master", 1),
        &PreparationContext::new(directory.path(), EVENT_PROBE_RATE_HZ),
    )
    .expect("convolution patch prepares");
    RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        EVENT_PROBE_RATE_HZ as f32,
        &PreparedSamplerAssets::empty(),
        CONVOLUTION_PROBE_FRAMES,
    )
}

/// Feed one negative impulse through an impulse response of two taps.
#[test]
fn convolution_applies_its_impulse_response_and_resets_without_realtime_allocation() {
    let mut processor = root_convolution_processor(&[-0.5, -0.25]);
    let mut impulse = block_buses(1, CONVOLUTION_PROBE_FRAMES);
    impulse[0][0][0] = -1.0;
    let silence = block_buses(1, CONVOLUTION_PROBE_FRAMES);
    let mut outputs = block_buses(1, CONVOLUTION_PROBE_FRAMES);
    let mut expected = vec![0.0; CONVOLUTION_PROBE_FRAMES];
    expected[0] = 0.5;
    expected[1] = 0.25;

    let allocations = count_current_thread_allocations(|| {
        processor.render_root_buses(&impulse, &mut outputs);
        processor.render_root_buses(&silence, &mut outputs);
        processor.render_root_buses(&silence, &mut outputs);
        assert_signal(&outputs[0][0], &expected);
        processor.render_root_buses(&silence, &mut outputs);

        processor.render_root_buses(&impulse, &mut outputs);
        processor.render_root_buses(&silence, &mut outputs);
        processor.reset();
        processor.render_root_buses(&silence, &mut outputs);
        assert_signal(&outputs[0][0], &[0.0; CONVOLUTION_PROBE_FRAMES]);
    });
    assert_eq!(
        allocations, 0,
        "because completing a partition must reuse the buffers sized at preparation"
    );
}

/// A response spanning three partitions is heard in full: each tap sounds at
/// its own index after one partition of latency.
#[test]
fn convolution_renders_a_multi_partition_response_without_realtime_allocation() {
    const LATENCY: usize = crate::convolution::Convolution::BLOCK_SIZE;
    const MIDDLE_TAP: usize = 700;
    const LAST_TAP: usize = 1300;
    const BLOCKS: usize = 8;
    let mut taps = vec![0.0; LAST_TAP + 1];
    taps[0] = -0.5;
    taps[MIDDLE_TAP] = -0.25;
    taps[LAST_TAP] = -0.125;
    let mut processor = root_convolution_processor(&taps);
    let mut impulse = block_buses(1, CONVOLUTION_PROBE_FRAMES);
    impulse[0][0][0] = -1.0;
    let silence = block_buses(1, CONVOLUTION_PROBE_FRAMES);
    let mut outputs = block_buses(1, CONVOLUTION_PROBE_FRAMES);
    let mut rendered = vec![0.0; BLOCKS * CONVOLUTION_PROBE_FRAMES];

    let allocations = count_current_thread_allocations(|| {
        for (block, target) in rendered.chunks_mut(CONVOLUTION_PROBE_FRAMES).enumerate() {
            let input = if block == 0 { &impulse } else { &silence };
            processor.render_root_buses(input, &mut outputs);
            target.copy_from_slice(&outputs[0][0]);
        }
    });

    assert_eq!(
        allocations, 0,
        "because every partition's buffers are sized at preparation"
    );
    let mut expected = vec![0.0; rendered.len()];
    expected[LATENCY] = 0.5;
    expected[LATENCY + MIDDLE_TAP] = 0.25;
    expected[LATENCY + LAST_TAP] = 0.125;
    for (frame, (actual, expected)) in rendered.iter().zip(&expected).enumerate() {
        assert!(
            (actual - expected).abs() < 1e-5,
            "because each tap sounds once, at its own index after the latency: frame {frame} was {actual}, expected {expected}"
        );
    }
}

/// A one-voice oldest-steal poly patch around `voice`, whose `tail` is heard.
fn event_voice_patch(assets: &str, signal: &str, tail: &str, voice: &str) -> String {
    format!(
        r#"{assets}
ports:
  - {{ name: master, direction: output, signal: {signal}, channels: 1, maps_from: voices.out }}
module_definitions:
  - type: event_voice
    ports:
      - {{ name: out, direction: output, signal: {signal}, channels: 1, maps_from: {tail} }}
{voice}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: voices, type: poly, static: {{ definition: event_voice, max_voices: 1, allocation: {} }} }}
connections:
  - {{ from: midi.events, to: voices.notes }}
"#,
        crate::kernel::POLY_ALLOCATION_OLDEST_STEAL
    )
}

/// Hold one voice for two blocks, steal it with `second_note`, and return all
/// three blocks.
fn held_then_stolen_event_voice(
    processor: &mut RealtimeGraphProcessor,
    second_note: u8,
) -> [[f32; VOICE_PROBE_FRAMES]; 3] {
    let mut outputs = block_buses(1, VOICE_PROBE_FRAMES);
    let mut blocks = [[0.0; VOICE_PROBE_FRAMES]; 3];
    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        for (index, block) in blocks.iter_mut().enumerate() {
            if index == 2 {
                processor.note_on(second_note, 100);
            }
            render_block(processor, &mut outputs);
            block.copy_from_slice(&outputs[0][0]);
        }
    });
    assert_eq!(allocations, 0);
    blocks
}

fn event_voice(tail: &str, voice: &str) -> [[f32; VOICE_PROBE_FRAMES]; 3] {
    let mut processor = event_processor(
        &event_voice_patch("", "control", tail, voice),
        VOICE_PROBE_FRAMES,
        std::path::Path::new("."),
        &PreparedSamplerAssets::empty(),
    );
    held_then_stolen_event_voice(&mut processor, 64)
}

/// Frames `first..first + VOICE_PROBE_FRAMES` of a signal of one value per frame.
fn voice_ramp(first: usize, value: impl Fn(usize) -> f32) -> [f32; VOICE_PROBE_FRAMES] {
    std::array::from_fn(|frame| value(first + frame))
}

#[test]
fn stolen_poly_decay_voice_restarts_its_fall_without_realtime_allocation() {
    let [first, held, stolen] = event_voice(
        "probe.value",
        "    modules:\n      - { id: probe, type: decay, static: { curve: linear }, defaults: { time_ms: 32.0 } }\n    connections:\n      - { from: voice.gate, to: probe.trigger }\n",
    );
    let fall = |frame: usize| 1.0 - frame as f32 / 32.0;
    assert_eq!(first, voice_ramp(0, fall));
    assert_eq!(held, voice_ramp(VOICE_PROBE_FRAMES, fall));
    assert_eq!(stolen, first);
}

#[test]
fn stolen_poly_adsr_voice_restarts_its_attack_without_realtime_allocation() {
    let [first, held, stolen] = event_voice(
        "probe.value",
        "    modules:\n      - { id: probe, type: adsr, defaults: { attack: 32.0 } }\n    connections:\n      - { from: voice.gate, to: probe.gate }\n",
    );
    let attack = |frame: usize| frame as f32 / 32.0;
    assert_signal(&first, &voice_ramp(0, attack));
    assert_signal(&held, &voice_ramp(VOICE_PROBE_FRAMES, attack));
    assert_eq!(stolen, first);
}

#[test]
fn stolen_poly_note_to_control_voice_restarts_its_gate_without_realtime_allocation() {
    let voice = "    modules:\n      - { id: probe, type: note_to_control }\n    connections:\n      - { from: voice.gate, to: probe.events }\n";
    let [first, held, stolen] = event_voice("probe.velocity", voice);
    assert_signal(&first, &[100.0 / 127.0; VOICE_PROBE_FRAMES]);
    assert_eq!(held, first);
    assert_eq!(stolen, first);
    assert_eq!(
        event_voice("probe.slide", voice),
        [[0.0; VOICE_PROBE_FRAMES]; 3],
        "a stolen voice does not slide from the previous note"
    );
}

#[test]
fn poly_event_filter_and_impulse_children_hit_only_the_filtered_note() {
    let voice = "    modules:\n      - { id: only, type: event_filter, static: { note: 64 } }\n      - { id: probe, type: impulse }\n    connections:\n      - { from: voice.gate, to: only.events_in }\n      - { from: only.events_out, to: probe.trigger }\n";
    let mut processor = event_processor(
        &event_voice_patch("", "audio", "probe.audio", voice),
        VOICE_PROBE_FRAMES,
        std::path::Path::new("."),
        &PreparedSamplerAssets::empty(),
    );
    let [first, held, stolen] = held_then_stolen_event_voice(&mut processor, 64);
    assert_eq!(first, [0.0; VOICE_PROBE_FRAMES]);
    assert_eq!(held, [0.0; VOICE_PROBE_FRAMES]);
    assert_eq!(
        stolen,
        voice_ramp(0, |frame| if frame == 0 { 1.0 } else { 0.0 })
    );
}

/// Forty-eight falling PCM16 values, three voice blocks long.
fn long_sample() -> Vec<f32> {
    (0..3 * VOICE_PROBE_FRAMES)
        .map(|frame| -0.75 + frame as f32 / 128.0)
        .collect()
}

const LONG_SOURCE_DECLARATION: &str = "assets:\n  sample_sources:\n    - id: hit\n      path: hit.wav\n      regions: [{ id: body, start_frame: 0, end_frame: 48 }]\n      slices: [{ id: whole, start_frame: 0, end_frame: 48 }]\n";

fn sample_voice_processor(assets: &str, module: &str) -> RealtimeGraphProcessor {
    let (directory, _) = sample_fixture("probe", &long_sample());
    let voice = format!(
        "    modules:\n      - {module}\n    connections:\n      - {{ from: voice.gate, to: probe.trigger }}\n"
    );
    event_processor(
        &event_voice_patch(assets, "audio", "probe.audio", &voice),
        VOICE_PROBE_FRAMES,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    )
}

#[test]
fn stolen_poly_sample_voices_restart_their_cursors_without_realtime_allocation() {
    let sample = long_sample();
    for (assets, module) in [
        (
            "",
            "{ id: probe, type: sampler, static: { sample: { kind: sample, path: hit.wav } }, defaults: { rate: 1.0 } }",
        ),
        (
            LONG_SOURCE_DECLARATION,
            "{ id: probe, type: sample_player, static: { source: hit, region: body, channels: 1 } }",
        ),
        (
            LONG_SOURCE_DECLARATION,
            "{ id: probe, type: sample_slicer, static: { source: hit, slice_table: hit, channels: 1 } }",
        ),
    ] {
        let mut processor = sample_voice_processor(assets, module);
        let [first, held, stolen] = held_then_stolen_event_voice(&mut processor, 64);
        assert_eq!(first, sample[..VOICE_PROBE_FRAMES], "{module}");
        assert_eq!(
            held,
            sample[VOICE_PROBE_FRAMES..2 * VOICE_PROBE_FRAMES],
            "{module}"
        );
        assert_eq!(stolen, first, "{module}");
    }
}

#[test]
fn finished_one_shot_slicer_voice_retires_without_a_note_off() {
    let mut processor = sample_voice_processor(
        LONG_SOURCE_DECLARATION,
        "{ id: probe, type: sample_slicer, static: { source: hit, slice_table: hit, channels: 1 } }",
    );
    let mut outputs = block_buses(1, VOICE_PROBE_FRAMES);
    processor.note_on(60, 100);
    render_block(&mut processor, &mut outputs);
    assert_eq!(
        processor.prepared_poly_runtime_regions()[0].active_voice_count(),
        1
    );
    for _ in 0..3 {
        render_block(&mut processor, &mut outputs);
    }
    assert_eq!(
        processor.prepared_poly_runtime_regions()[0].active_voice_count(),
        0
    );
}

#[test]
fn stolen_poly_convolution_voice_restarts_empty_without_realtime_allocation() {
    const FRAMES: usize = crate::convolution::Convolution::BLOCK_SIZE;
    let (directory, _) = sample_fixture("probe", &[-0.5, -0.25]);
    let voice = audio_voice(&format!(
        "{{ id: probe, type: convolution, {CONVOLUTION_STATIC} }}"
    ));
    let mut processor = event_processor(
        &event_voice_patch("", "audio", "probe.audio_out", &voice),
        FRAMES,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    );
    let mut outputs = block_buses(1, FRAMES);
    let allocations = count_current_thread_allocations(|| {
        processor.note_on(60, 100);
        render_block(&mut processor, &mut outputs);
        assert_eq!(outputs[0][0], [0.0; FRAMES]);
        render_block(&mut processor, &mut outputs);
        assert_signal(&outputs[0][0][..3], &[0.125, 0.1875, 0.1875]);
        processor.note_on(64, 100);
        render_block(&mut processor, &mut outputs);
        assert_eq!(
            outputs[0][0], [0.0; FRAMES],
            "a stolen voice restarts empty"
        );
    });
    assert_eq!(
        allocations, 0,
        "because each block here completes a partition inside the poly region"
    );
}

#[test]
fn root_only_event_kinds_are_rejected_inside_a_poly_voice() {
    for (tail, module, signal) in [
        (
            "probe.rate",
            "{ id: probe, type: note_to_rate }\n    connections:\n      - { from: voice.gate, to: probe.events }",
            "control",
        ),
        (
            "tail.audio",
            "{ id: probe, type: midi_input }\n      - { id: tail, type: impulse }\n    connections:\n      - { from: probe.events, to: tail.trigger }",
            "audio",
        ),
    ] {
        let patch = load_kernel_patch_str(&event_voice_patch(
            "",
            signal,
            tail,
            &format!("    modules:\n      - {module}\n"),
        ))
        .expect("rejected voice patch loads");
        let settings = RenderSettings {
            sample_rate_hz: EVENT_PROBE_RATE_HZ,
            block_size_frames: VOICE_PROBE_FRAMES as u32,
            duration_frames: VOICE_PROBE_FRAMES as u64,
        };
        let error = prepare_kernel_patch(&patch, &settings)
            .expect_err("a root-only kind cannot render inside a voice");
        assert!(
            error.to_string().contains("child module 'probe'"),
            "{error}"
        );
    }
}

/// Audio is stereo and the control path is mono, so the delay needs one ring
/// per output channel over both ports, not one per channel of the widest port.
#[test]
fn feedback_delay_delays_its_audio_and_control_paths_separately_without_realtime_allocation() {
    let patch = load_kernel_patch_str(&format!(
        r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 2, maps_to: probe.audio_in }}
  - {{ name: amount, direction: input, signal: control, channels: 1, maps_to: probe.value }}
  - {{ name: master, direction: output, signal: audio, channels: 2, maps_from: probe.audio_out }}
  - {{ name: value, direction: output, signal: control, channels: 1, maps_from: probe.value }}
modules:
  - {{ id: probe, type: feedback_delay, static: {{ channels: 2, delay_samples: {CHARACTERIZATION_BLOCK_FRAMES} }} }}
connections: []
"#
    ))
    .expect("feedback delay patch loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: CHARACTERIZATION_BLOCK_FRAMES as u32,
        duration_frames: CHARACTERIZATION_BLOCK_FRAMES as u64,
    };
    let prepared = prepare_kernel_graph_with_buses(
        patch.root(),
        patch.registry(),
        &settings,
        &HostBuses::new()
            .with_input("source", 2)
            .with_input("amount", 1)
            .with_output("master", 2)
            .with_output("value", 1),
    )
    .expect("feedback delay patch prepares");
    let mut processor = RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        CHARACTERIZATION_BLOCK_FRAMES,
    );
    const AMOUNT: [f32; CHARACTERIZATION_BLOCK_FRAMES] = [-0.75, 0.625, -0.5, 0.375];
    let inputs = vec![
        vec![PROBE_LEFT.to_vec(), PROBE_RIGHT.to_vec()],
        vec![AMOUNT.to_vec()],
    ];
    let mut outputs = vec![
        vec![vec![0.0; CHARACTERIZATION_BLOCK_FRAMES]; 2],
        vec![vec![0.0; CHARACTERIZATION_BLOCK_FRAMES]],
    ];
    const SILENCE: [f32; CHARACTERIZATION_BLOCK_FRAMES] = [0.0; CHARACTERIZATION_BLOCK_FRAMES];

    let allocations = count_current_thread_allocations(|| {
        for _ in 0..2 {
            processor.render_root_buses(&inputs, &mut outputs);
            assert_eq!(outputs[0][0], SILENCE);
            assert_eq!(outputs[0][1], SILENCE);
            assert_eq!(outputs[1][0], SILENCE);
            processor.render_root_buses(&inputs, &mut outputs);
            assert_eq!(outputs[0][0], PROBE_LEFT);
            assert_eq!(outputs[0][1], PROBE_RIGHT);
            assert_eq!(outputs[1][0], AMOUNT);
            processor.reset();
        }
    });

    assert_eq!(allocations, 0);
}

#[test]
fn stolen_poly_feedback_delay_voice_restarts_empty_without_realtime_allocation() {
    let [first, held, stolen] = held_then_stolen_voice(
        48_000,
        "probe.audio_out",
        &audio_voice(&format!(
            "{{ id: probe, type: feedback_delay, static: {{ delay_samples: {VOICE_PROBE_FRAMES} }} }}"
        )),
    );
    assert_eq!(first, [0.0; VOICE_PROBE_FRAMES]);
    assert_eq!(held, [-0.25; VOICE_PROBE_FRAMES]);
    assert_eq!(stolen, first);
}

/// One zone over the whole keyboard that plays `region` of the sample source.
fn sample_map_declaration(source: &str, region: &str) -> String {
    format!(
        "{source}  sample_maps:\n    - id: kit\n      zones: [{{ id: whole, region: hit.{region}, key_range: [0, 127], velocity_range: [1, 127] }}]\n"
    )
}

const SAMPLE_MAP_PLAYER_MODULE: &str = "{ id: probe, type: sample_map_player, static: { sample_map: kit, channels: 1, max_voices: 1 } }";

#[test]
fn sample_map_player_plays_its_zone_without_realtime_allocation() {
    let (directory, _) = sample_fixture("probe", &EVENT_SAMPLE);
    let mut processor = event_processor(
        &midi_patch(
            &sample_map_declaration(SOURCE_DECLARATION, "body"),
            &format!("  - {SAMPLE_MAP_PLAYER_MODULE}\n"),
            &["probe.audio"],
            "  - { from: midi.events, to: probe.note }\n",
        ),
        EVENT_BLOCK_FRAMES,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    );
    assert_sample_playback(&mut processor, &EVENT_SAMPLE[..4], &EVENT_SAMPLE[4..]);
}

#[test]
fn stolen_poly_sample_map_voice_restarts_and_retires_without_realtime_allocation() {
    let sample = long_sample();
    let (directory, _) = sample_fixture("probe", &sample);
    let mut processor = event_processor(
        &event_voice_patch(
            &sample_map_declaration(LONG_SOURCE_DECLARATION, "body"),
            "audio",
            "probe.audio",
            &format!(
                "    modules:\n      - {SAMPLE_MAP_PLAYER_MODULE}\n    connections:\n      - {{ from: voice.gate, to: probe.note }}\n"
            ),
        ),
        VOICE_PROBE_FRAMES,
        directory.path(),
        &PreparedSamplerAssets::empty(),
    );
    let [first, held, stolen] = held_then_stolen_event_voice(&mut processor, 64);
    assert_eq!(first, sample[..VOICE_PROBE_FRAMES]);
    assert_eq!(held, sample[VOICE_PROBE_FRAMES..2 * VOICE_PROBE_FRAMES]);
    assert_eq!(stolen, first);

    let mut outputs = block_buses(1, VOICE_PROBE_FRAMES);
    for _ in 0..3 {
        render_block(&mut processor, &mut outputs);
    }
    assert_eq!(
        processor.prepared_poly_runtime_regions()[0].active_voice_count(),
        0,
        "a finished one-shot voice retires without a note off"
    );
}

const SPECTRAL_PROBE_LEVEL: f32 = -0.25;

/// Frames `VOICE_PROBE_FRAMES..` of a constant through one analysis window of
/// that length: the Hann fade-in of the first window, then overlap-add unity.
fn spectral_fade_in(level: f32) -> [f32; VOICE_PROBE_FRAMES] {
    voice_ramp(1, |frame| {
        let window = if frame < VOICE_PROBE_FRAMES / 2 {
            let turn = std::f32::consts::TAU * frame as f32 / VOICE_PROBE_FRAMES as f32;
            0.5 * (1.0 - turn.cos())
        } else {
            1.0
        };
        level * window
    })
}

fn spectral_module() -> String {
    format!(
        "{{ id: probe, type: spectral_processor, static: {{ fft_size: {VOICE_PROBE_FRAMES}, mode: passthrough }} }}"
    )
}

#[test]
fn spectral_processor_resynthesizes_signed_audio_and_resets_without_realtime_allocation() {
    let outputs = probe_two_blocks(
        &format!(
            r#"
ports:
  - {{ name: source, direction: input, signal: audio, channels: 1, maps_to: probe.audio_in }}
  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: probe.audio_out }}
modules:
  - {}
connections: []
"#,
            spectral_module()
        ),
        48_000,
        VOICE_PROBE_FRAMES,
        Some(("source", &[SPECTRAL_PROBE_LEVEL; 2 * VOICE_PROBE_FRAMES])),
        &["master"],
    );
    let (latent, sounding) = outputs[0].split_at(VOICE_PROBE_FRAMES);
    assert_signal(latent, &[0.0; VOICE_PROBE_FRAMES]);
    assert_signal(sounding, &spectral_fade_in(SPECTRAL_PROBE_LEVEL));
}

#[test]
fn stolen_poly_spectral_voice_restarts_empty_without_realtime_allocation() {
    let [first, held, stolen] =
        held_then_stolen_voice(48_000, "probe.audio_out", &audio_voice(&spectral_module()));
    assert_signal(&first, &[0.0; VOICE_PROBE_FRAMES]);
    assert_signal(&held, &spectral_fade_in(SPECTRAL_PROBE_LEVEL));
    assert_eq!(stolen, first);
}

/// Emits its input events, scales one control and counts blocks downwards.
const SCRIPT_PROBE_PATCH: &str = r#"
ports:
  - { name: count, direction: output, signal: control, channels: 1, maps_from: probe.count }
  - { name: untouched, direction: output, signal: control, channels: 1, maps_from: probe.untouched }
  - { name: hit, direction: output, signal: audio, channels: 1, maps_from: hit.audio }
module_definitions:
  - type: counter
    implementation: script
    static_params:
      - { name: language, type: enum, default: rhai, allowed_values: [rhai] }
      - { name: source, type: string }
    ports:
      - { name: events, direction: input, signal: event, channels: 1 }
      - { name: step, direction: input, signal: control, channels: 1, default: 1 }
      - { name: count, direction: output, signal: control, channels: 1 }
      - { name: untouched, direction: output, signal: control, channels: 1 }
      - { name: fired, direction: output, signal: event, channels: 1 }
modules:
  - { id: midi, type: midi_input }
  - id: probe
    type: counter
    static:
      source: |
        fn process(ctx) {
          let count = ctx.state_get("count") - ctx.controls.step;
          ctx.state_set("count", count);
          ctx.control("count", count);
          for event in ctx.events { ctx.emit("fired", event); }
        }
    defaults: { step: 0.25 }
  - { id: hit, type: impulse }
connections:
  - { from: midi.events, to: probe.events }
  - { from: probe.fired, to: hit.trigger }
"#;

#[test]
fn a_script_plays_live_and_takes_no_memory() {
    let mut processor = simple_event_processor(SCRIPT_PROBE_PATCH);
    let mut outputs = block_buses(3, EVENT_BLOCK_FRAMES);
    assert!(processor.can_render_root_buses());

    for block in 1..=50 {
        processor.note_on(60, 100);
        let allocations = count_current_thread_allocations(|| {
            assert_eq!(
                processor.render_root_buses(&[], &mut outputs),
                EVENT_BLOCK_FRAMES
            );
        });
        assert_eq!(allocations, 0, "in block {block}");
        assert_eq!(outputs[0][0], [-0.25 * block as f32; EVENT_BLOCK_FRAMES]);
        assert_eq!(outputs[1][0], [0.0; EVENT_BLOCK_FRAMES]);
        assert_eq!(
            outputs[2][0],
            [1.0, 0.0, 0.0, 0.0],
            "the note fires in its block"
        );
    }
    assert_eq!(count_current_thread_allocations(|| processor.reset()), 0);
    processor.render_root_buses(&[], &mut outputs);
    assert_eq!(
        outputs[0][0], [-0.25; EVENT_BLOCK_FRAMES],
        "reset clears script state"
    );
    assert_eq!(processor.script_reports()[0].take(), None);
}

const CHORD_PATCH: &str = r#"
ports:
  - { name: level, direction: output, signal: audio, channels: 1, maps_from: voices.audio }
module_definitions:
  - type: held
    ports:
      - { name: audio, direction: output, signal: audio, channels: 1, maps_from: one.out }
    modules:
      - { id: envelope, type: adsr, defaults: { attack: 0, decay: 0, sustain: 1, release: 0 } }
      - { id: one, type: control_to_audio }
    connections:
      - { from: voice.gate, to: envelope.gate }
      - { from: envelope.value, to: one.in }
  - type: chorder
    implementation: script
    static_params:
      - { name: language, type: enum, default: rhai, allowed_values: [rhai] }
      - { name: source, type: string }
    ports:
      - { name: notes, direction: input, signal: event, channels: 1 }
      - { name: played, direction: output, signal: event, channels: 1 }
modules:
  - { id: midi, type: midi_input }
  - id: chord
    type: chorder
    static:
      source: |
        fn process(ctx) {
          for event in ctx.events {
            for up in [0, 4, 7] { let more = event; more.note += up; ctx.emit("played", more); }
          }
        }
  - { id: voices, type: poly, static: { definition: held, max_voices: 4, allocation: oldest-steal } }
connections:
  - { from: midi.events, to: chord.notes }
  - { from: chord.played, to: voices.notes }
"#;

#[test]
fn a_script_turns_one_note_into_a_chord_in_its_block() {
    let mut processor = simple_event_processor(CHORD_PATCH);
    let mut outputs = block_buses(1, EVENT_BLOCK_FRAMES);
    processor.note_on(60, 100);
    processor.render_root_buses(&[], &mut outputs);
    assert_eq!(outputs[0][0], [3.0; EVENT_BLOCK_FRAMES]);
}

#[test]
fn a_script_over_its_limit_is_told_of_and_the_rest_plays_on() {
    let after_the_first = |body: &str| {
        let source = format!("if ctx.events.len() > 0 {{ {body} }}\n          let count =");
        let mut processor =
            simple_event_processor(&SCRIPT_PROBE_PATCH.replacen("let count =", &source, 1));
        let mut outputs = block_buses(3, EVENT_BLOCK_FRAMES);
        let mut counts = Vec::new();
        for has_note in [false, true, false] {
            if has_note {
                processor.note_on(60, 100);
            }
            processor.render_root_buses(&[], &mut outputs);
            counts.push(outputs[0][0][0]);
        }
        let report = &processor.script_reports()[0];
        (counts, report.take().unwrap_or_default(), report.take())
    };
    let (counts, told, more) = after_the_first("loop {}");
    assert_eq!(counts, [-0.25, 0.0, -0.5], "it goes on in the next block");
    assert!(
        told.contains("'probe'") && told.contains("budget 10000"),
        "{told}"
    );
    assert_eq!(more, None, "it is told once");

    let (counts, told, _) = after_the_first(
        "let all = []; let long = `0123456789012345`; loop { long += long; all.push(long); }",
    );
    assert_eq!(
        counts,
        [-0.25, 0.0, 0.0],
        "one that wants too much memory is stopped"
    );
    assert!(
        told.contains("'probe'") && told.contains("memory limit of 1048576 bytes"),
        "{told}"
    );
}

/// What a test script's `fired` output drives: the port it maps to `output`,
/// and its module. Blocks are split at every note when a patch has a `poly`.
struct ScriptTarget {
    output: &'static str,
    signal: &'static str,
    module: String,
    input: &'static str,
}

const HELD_PITCH: &str = "target.held_pitch";

fn impulse_target() -> ScriptTarget {
    ScriptTarget {
        output: "target.audio",
        signal: "audio",
        module: "{ id: target, type: impulse }".to_string(),
        input: "target.trigger",
    }
}

/// One voice. `held_pitch` is its pitch ratio while its gate is open, and
/// `velocity` its velocity, which does not follow the gate.
fn voice_target(output: &'static str) -> ScriptTarget {
    ScriptTarget {
        output,
        signal: "control",
        module: format!(
            "{{ id: target, type: poly, static: {{ definition: held_voice, max_voices: 1, allocation: {} }} }}",
            crate::kernel::POLY_ALLOCATION_OLDEST_STEAL
        ),
        input: "target.notes",
    }
}

/// What a script's target puts out. The script's inputs `middle_c` and `d`
/// each receive one of the two notes, at full velocity.
fn script_target_samples(
    target: &ScriptTarget,
    process_body: &str,
    block_frames: u32,
    notes: &[(u64, u8)],
) -> Vec<f32> {
    const FRAMES: usize = 64;
    let ScriptTarget {
        output,
        signal,
        module,
        input,
    } = target;
    let yaml = format!(
        r#"
ports:
  - {{ name: output, direction: output, signal: {signal}, channels: 1, maps_from: {output} }}
module_definitions:
  - type: held_voice
    ports:
      - {{ name: held_pitch, direction: output, signal: control, channels: 1, maps_from: pitch.value }}
      - {{ name: velocity, direction: output, signal: control, channels: 1, maps_from: velocity.sum }}
    modules:
      - {{ id: held, type: adsr, defaults: {{ attack: 0, decay: 0, sustain: 1, release: 0 }} }}
      - {{ id: pitch, type: control_multiply }}
      - {{ id: velocity, type: control_mixer }}
    connections:
      - {{ from: voice.gate, to: held.gate }}
      - {{ from: held.value, to: pitch.base }}
      - {{ from: voice.note, to: pitch.factor }}
      - {{ from: voice.velocity, to: velocity.inputs }}
  - type: router
    implementation: script
    static_params:
      - {{ name: language, type: enum, default: rhai, allowed_values: [rhai] }}
      - {{ name: source, type: string }}
    ports:
      - {{ name: middle_c, direction: input, signal: event, channels: 1 }}
      - {{ name: d, direction: input, signal: event, channels: 1 }}
      - {{ name: fired, direction: output, signal: event, channels: 1 }}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: only_c, type: event_filter, static: {{ note: 60 }} }}
  - {{ id: only_d, type: event_filter, static: {{ note: 62 }} }}
  - id: probe
    type: router
    static:
      source: "fn process(ctx) {{ {process_body} }}"
  - {module}
connections:
  - {{ from: midi.events, to: only_c.events_in }}
  - {{ from: midi.events, to: only_d.events_in }}
  - {{ from: only_c.events_out, to: probe.middle_c }}
  - {{ from: only_d.events_out, to: probe.d }}
  - {{ from: probe.fired, to: {input} }}
"#
    );
    let patch = load_kernel_patch_str(&yaml).expect("script patch parses");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: block_frames,
        duration_frames: FRAMES as u64,
    };
    let prepared = prepare_kernel_patch(&patch, &settings).expect("script patch prepares");
    let events = notes
        .iter()
        .map(|&(frame, note)| {
            crate::core::TimedInputEvent::new(
                frame,
                crate::script::ScriptEvent::NoteOn {
                    note,
                    velocity: 127,
                },
            )
        })
        .collect();
    let buses = render_kernel_offline_named(&prepared, events, &PreparedSamplerAssets::empty())
        .expect("script patch renders offline");
    buses[0].1[0].clone()
}

/// The frames at which a script's target is not silent.
fn script_target_frames(
    target: &ScriptTarget,
    process_body: &str,
    block_frames: u32,
    notes: &[(u64, u8)],
) -> Vec<usize> {
    script_target_samples(target, process_body, block_frames, notes)
        .iter()
        .enumerate()
        .filter(|&(_, sample)| *sample != 0.0)
        .map(|(frame, _)| frame)
        .collect()
}

fn script_hit_frames(process_body: &str, notes: &[(u64, u8)]) -> Vec<usize> {
    script_target_frames(&impulse_target(), process_body, 64, notes)
}

const PASS_EVENTS_ON: &str = "for event in ctx.events { ctx.emit(`fired`, event); }";

#[test]
fn a_note_routed_through_a_script_keeps_its_frame_at_any_block_size() {
    for block_frames in [4, 8, 64] {
        let first_frame = |target: &ScriptTarget| {
            script_target_frames(target, PASS_EVENTS_ON, block_frames, &[(21, 60)])
                .first()
                .copied()
        };
        assert_eq!(
            [
                first_frame(&impulse_target()),
                first_frame(&voice_target(HELD_PITCH))
            ],
            [Some(21); 2],
            "a script must not move a note to the start of its {block_frames}-frame block"
        );
    }
}

#[test]
fn script_events_from_several_ports_arrive_in_time_order() {
    assert_eq!(
        script_hit_frames("ctx.emit(`fired`, ctx.events[0]);", &[(1, 62), (3, 60)]),
        [1],
        "the earliest event comes first, whichever port it arrived on"
    );
}

#[test]
fn a_script_moves_an_event_within_the_block() {
    for (offset, expected, reason) in [
        ("event.offset + 2", 5, "an event moves with its offset"),
        (
            "event.offset - 100",
            0,
            "the block's first frame is the earliest",
        ),
        (
            "event.offset + 100",
            63,
            "the block's last frame is the latest",
        ),
        ("9000000000000000000", 63, "so is any later frame"),
    ] {
        let body = format!(
            "for event in ctx.events {{ event.offset = {offset}; ctx.emit(`fired`, event); }}"
        );
        assert_eq!(script_hit_frames(&body, &[(3, 60)]), [expected], "{reason}");
    }
}

#[test]
fn script_events_emitted_out_of_order_take_effect_in_time_order() {
    let body = "ctx.emit(`fired`, #{ type: `note_off`, note: 60, offset: 9 }); ctx.emit(`fired`, #{ type: `note_on`, note: 60, velocity: 100, offset: 2 });";

    let held = script_target_frames(&voice_target(HELD_PITCH), body, 64, &[]);

    assert_eq!(
        held,
        (2..9).collect::<Vec<_>>(),
        "a note-off emitted before its note-on must still release the voice"
    );
}

/// Each change of a signal as the frame and its new value, from silence.
fn changes(samples: &[f32]) -> Vec<(usize, f32)> {
    let mut previous = 0.0;
    let mut changes = Vec::new();
    for (frame, &sample) in samples.iter().enumerate() {
        if sample != previous {
            changes.push((frame, sample));
            previous = sample;
        }
    }
    changes
}

#[test]
fn a_scripted_note_takes_over_a_voice_at_its_own_frame() {
    const EMIT_TWO_NOTES: &str = "ctx.emit(`fired`, #{ type: `note_on`, note: 60, velocity: 127, offset: 5 }); ctx.emit(`fired`, #{ type: `note_on`, note: 72, velocity: 127, offset: 30 });";
    const EMIT_A_GAP: &str = "ctx.emit(`fired`, #{ type: `note_on`, note: 60, velocity: 127 }); ctx.emit(`fired`, #{ type: `note_off`, note: 60, offset: 10 }); ctx.emit(`fired`, #{ type: `note_on`, note: 72, velocity: 127, offset: 30 });";
    const DELAY_BY_8: &str =
        "for event in ctx.events { event.offset += 8; ctx.emit(`fired`, event); }";
    let d_ratio = 2.0f32.powf(2.0 / 12.0);

    for (output, body, notes, expected, reason) in [
        (
            HELD_PITCH,
            EMIT_TWO_NOTES,
            &[][..],
            vec![(5, 1.0), (30, 2.0)],
            "the first note keeps its pitch until the second one steals its voice",
        ),
        (
            HELD_PITCH,
            EMIT_A_GAP,
            &[],
            vec![(0, 1.0), (10, 0.0), (30, 2.0)],
            "a released note is silent until the next one",
        ),
        (
            HELD_PITCH,
            DELAY_BY_8,
            &[(0, 60), (32, 62)],
            vec![(8, 1.0), (40, d_ratio)],
            "a held note sounds until the delayed note replaces it",
        ),
        (
            "target.velocity",
            DELAY_BY_8,
            &[(0, 60)],
            vec![(8, 1.0)],
            "a voice's controls start with its note",
        ),
    ] {
        let block_frames = if notes.is_empty() { 64 } else { 32 };
        let samples = script_target_samples(&voice_target(output), body, block_frames, notes);
        assert_eq!(changes(&samples), expected, "{reason}");
    }
}

/// Two voices whose outputs depend on their gate, a second event input, a
/// moving control input and the block clock, which times an envelope's release.
/// `source` is the module output that plays them.
fn render_played_by(source: &str, notes: Vec<crate::core::TimedInputEvent>) -> Vec<Vec<f32>> {
    let yaml = format!(
        r#"
ports:
  - {{ name: level, direction: output, signal: control, channels: 1, maps_from: voices.level }}
  - {{ name: gated, direction: output, signal: audio, channels: 1, maps_from: voices.gated }}
  - {{ name: forwarded, direction: output, signal: audio, channels: 1, maps_from: voices.forwarded }}
module_definitions:
  - type: probe_voice
    ports:
      - {{ name: sweep, direction: input, signal: control, channels: 1, maps_to: level.factor }}
      - {{ name: trigger, direction: input, signal: event, channels: 1, maps_to: forwarded.trigger }}
      - {{ name: level, direction: output, signal: control, channels: 1, maps_from: level.value }}
      - {{ name: gated, direction: output, signal: audio, channels: 1, maps_from: gated.audio }}
      - {{ name: forwarded, direction: output, signal: audio, channels: 1, maps_from: forwarded.audio }}
    modules:
      - {{ id: envelope, type: adsr, defaults: {{ attack: 1.5, decay: 1.5, sustain: 0.5, release: 2 }} }}
      - {{ id: level, type: control_multiply }}
      - {{ id: gated, type: impulse }}
      - {{ id: forwarded, type: impulse }}
    connections:
      - {{ from: voice.gate, to: envelope.gate }}
      - {{ from: voice.gate, to: gated.trigger }}
      - {{ from: envelope.value, to: level.base }}
  - type: tune
    implementation: script
    static_params:
      - {{ name: language, type: enum, default: rhai, allowed_values: [rhai] }}
      - {{ name: source, type: string }}
    ports:
      - {{ name: fired, direction: output, signal: event, channels: 1 }}
modules:
  - {{ id: midi, type: midi_input }}
  - id: tune
    type: tune
    static:
      source: |
        fn process(ctx) {{
          if ctx.state_get("played") == 0.0 {{
            ctx.emit("fired", #{{ type: "note_on", note: 60, velocity: 100, offset: 5 }});
            ctx.emit("fired", #{{ type: "note_on", note: 64, velocity: 100, offset: 20 }});
            ctx.emit("fired", #{{ type: "note_off", note: 64, offset: 37 }});
            ctx.emit("fired", #{{ type: "note_on", note: 72, velocity: 100, offset: 50 }});
          }}
          ctx.state_set("played", 1.0);
        }}
  - {{ id: sweep, type: lfo, defaults: {{ rate: 100 }} }}
  - {{ id: voices, type: poly, static: {{ definition: probe_voice, max_voices: 2, allocation: {} }} }}
connections:
  - {{ from: sweep.value, to: voices.sweep }}
  - {{ from: {source}, to: voices.notes }}
  - {{ from: {source}, to: voices.trigger }}
"#,
        crate::kernel::POLY_ALLOCATION_OLDEST_STEAL
    );
    let patch = load_kernel_patch_str(&yaml).expect("probe patch parses");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        duration_frames: 192,
    };
    let prepared = prepare_kernel_patch(&patch, &settings).expect("probe patch prepares");
    render_kernel_offline_named(&prepared, notes, &PreparedSamplerAssets::empty())
        .expect("probe patch renders offline")
        .into_iter()
        .map(|(_, mut channels)| channels.remove(0))
        .collect()
}

#[test]
fn scripted_notes_render_like_the_same_notes_from_midi() {
    use crate::core::TimedInputEvent;
    use crate::script::ScriptEvent::{NoteOff, NoteOn};
    let on = |frame, note| {
        TimedInputEvent::new(
            frame,
            NoteOn {
                note,
                velocity: 100,
            },
        )
    };

    let from_midi = render_played_by(
        "midi.events",
        vec![
            on(5, 60),
            on(20, 64),
            TimedInputEvent::new(37, NoteOff { note: 64 }),
            on(50, 72),
        ],
    );
    let from_script = render_played_by("tune.fired", Vec::new());

    assert_eq!(
        changes(&from_midi[1]).len(),
        8,
        "every note opens or closes one gate, and the last one also steals a voice"
    );
    for (bus, name) in ["level", "gated", "forwarded"].iter().enumerate() {
        assert_eq!(
            from_script[bus], from_midi[bus],
            "a voice must not be able to tell a scripted note from a MIDI one: {name}"
        );
    }
}

#[test]
fn a_new_script_event_without_an_offset_starts_the_block() {
    let emit = |fields: &str| {
        let body = format!(
            "if ctx.events.len() > 0 {{ ctx.emit(`fired`, #{{ type: `note_on`, note: 60, velocity: 100{fields} }}); }}"
        );
        script_hit_frames(&body, &[(3, 60)])
    };

    assert_eq!(emit(""), [0]);
    assert_eq!(
        emit(", offset: 1.5"),
        [0usize; 0],
        "an offset that is not an integer discards the event, like any other field of the wrong type"
    );
}

#[test]
fn voice_intrinsics_carry_each_notes_pitch_ratio_and_velocity() {
    let render = |intrinsic: &str| {
        let mut processor = event_processor(
            &event_voice_patch(
                "",
                "control",
                "probe.sum",
                &format!(
                    "    modules:\n      - {{ id: probe, type: control_mixer }}\n    connections:\n      - {{ from: voice.{intrinsic}, to: probe.inputs }}\n"
                ),
            ),
            VOICE_PROBE_FRAMES,
            std::path::Path::new("."),
            &PreparedSamplerAssets::empty(),
        );
        held_then_stolen_event_voice(&mut processor, 48)
    };
    let [first, held, stolen] = render(crate::kernel::VOICE_NOTE_OUTPUT);
    assert_eq!(first, [1.0; VOICE_PROBE_FRAMES]);
    assert_eq!(held, first);
    assert_eq!(
        stolen, [0.5; VOICE_PROBE_FRAMES],
        "an octave below middle C"
    );
    for block in render(crate::kernel::VOICE_VELOCITY_OUTPUT) {
        assert_eq!(block, [100.0 / 127.0; VOICE_PROBE_FRAMES]);
    }
}

mod circuit_models;
mod control_input_conventions;
mod diode_ladder;
mod drift;
mod filter_adjustments;
mod filter_oversampling;
mod modulation_semantics;
