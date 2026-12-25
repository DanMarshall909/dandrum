//! Prepared executor behaviour that only the processor's own fields expose.

use super::*;
use crate::kernel::document::load_kernel_patch_str;
use crate::patch::RenderSettings;

#[test]
fn prepared_event_executors_report_whether_they_are_sounding() {
    let directory = tempfile::tempdir().expect("owned sample root");
    let frames = [-0.5_f32; 64];
    crate::wav::write_wav_stereo_i16(
        std::fs::File::create(directory.path().join("hit.wav")).expect("sample file"),
        48_000,
        &frames,
        &frames,
    )
    .expect("sample written");
    let patch = load_kernel_patch_str(
        "assets:\n  sample_sources:\n    - id: hit\n      path: hit.wav\n      regions: [{ id: body, start_frame: 0, end_frame: 64 }]\nports:\n  - { name: env, direction: output, signal: control, channels: 1, maps_from: envelope.value }\n  - { name: raw, direction: output, signal: audio, channels: 1, maps_from: sampler.audio }\n  - { name: played, direction: output, signal: audio, channels: 1, maps_from: player.audio }\nmodules:\n  - { id: midi, type: midi_input }\n  - { id: envelope, type: adsr }\n  - { id: sampler, type: sampler, static: { sample: { kind: sample, path: hit.wav } } }\n  - { id: player, type: sample_player, static: { source: hit, region: body, channels: 1 } }\nconnections:\n  - { from: midi.events, to: envelope.gate }\n  - { from: midi.events, to: sampler.trigger }\n  - { from: midi.events, to: player.trigger }\n",
    )
    .expect("sounding patch loads");
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: 16,
        duration_frames: 16,
    };
    let context = crate::preparation::PreparationContext::new(directory.path(), 48_000);
    let prepared =
        crate::preparation::prepare_kernel_patch_with_context(&patch, &settings, &context)
            .expect("sounding patch prepares");
    let mut runtime = RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        48_000.0,
        &PreparedSamplerAssets::empty(),
        16,
    );
    let sounding = |runtime: &RealtimeGraphProcessor| {
        runtime
            .prepared_step_executors
            .iter()
            .filter(|executor| executor.is_active())
            .count()
    };
    assert_eq!(sounding(&runtime), 0);
    runtime.note_on(60, 100);
    let mut output = vec![vec![vec![0.0; 16]]; 3];
    assert_eq!(runtime.render_root_outputs(&mut output), 16);
    assert_eq!(sounding(&runtime), 3);
    runtime.reset();
    assert_eq!(sounding(&runtime), 0);
}

/// Legacy-compiled nodes carry no resources, so their sample and impulse
/// response are looked up by module id.
#[test]
fn sampler_and_convolution_fall_back_to_assets_keyed_by_module() {
    use crate::builtins::module_types;
    use crate::graph::{Cable, ModuleId, ModuleNode, PortRef, SignalType, builtin_ports};
    use std::collections::BTreeMap;

    const FRAMES: usize = crate::convolution::Convolution::BLOCK_SIZE;
    let node =
        |id: &str, module_type: &str, inputs: &[(&str, SignalType)], output: (&str, SignalType)| {
            inputs.iter().fold(
                ModuleNode::new(ModuleId::new(id), module_type).with_output(output.0, output.1),
                |node, input| node.with_input(input.0, input.1),
            )
        };
    let cable = |from: &str, from_port: &str, to: &str, to_port: &str| {
        Cable::new(
            PortRef::new(ModuleId::new(from), from_port),
            PortRef::new(ModuleId::new(to), to_port),
        )
    };
    let graph = Graph::new(
        vec![
            node(
                "midi",
                module_types::MIDI_INPUT,
                &[],
                (builtin_ports::EVENTS, SignalType::Event),
            ),
            node(
                "sampler",
                module_types::SAMPLER,
                &[
                    (builtin_ports::TRIGGER, SignalType::Event),
                    (builtin_ports::RATE, SignalType::Control),
                    (builtin_ports::START, SignalType::Control),
                    (builtin_ports::LOOP_ENABLED, SignalType::Control),
                    (builtin_ports::LOOP_START, SignalType::Control),
                    (builtin_ports::LOOP_END, SignalType::Control),
                ],
                (builtin_ports::AUDIO, SignalType::Audio),
            ),
            node(
                "conv",
                module_types::CONVOLUTION,
                &[
                    (builtin_ports::AUDIO_IN, SignalType::Audio),
                    (builtin_ports::MIX, SignalType::Control),
                ],
                (builtin_ports::AUDIO_OUT, SignalType::Audio),
            ),
        ],
        vec![
            cable(
                "midi",
                builtin_ports::EVENTS,
                "sampler",
                builtin_ports::TRIGGER,
            ),
            cable(
                "sampler",
                builtin_ports::AUDIO,
                "conv",
                builtin_ports::AUDIO_IN,
            ),
        ],
    );
    let assets = PreparedSamplerAssets::from_samples_by_module(BTreeMap::from([
        (
            "sampler".to_string(),
            crate::sample::LoadedSample::new(48_000, vec![-0.5; 2 * FRAMES]),
        ),
        (
            "conv".to_string(),
            crate::sample::LoadedSample::new(48_000, vec![-0.25]),
        ),
    ]));
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
        block_size_frames: FRAMES as u32,
        duration_frames: 0,
    };
    let compiled = compiled_patch::compile(&graph, &settings).expect("legacy graph compiles");
    let mut runtime =
        RealtimeGraphProcessor::from_compiled_patch(compiled, 48_000.0, &assets, FRAMES);
    let output = |runtime: &RealtimeGraphProcessor, kind: ModuleKind| {
        let step = runtime
            .render_plan
            .global_steps
            .iter()
            .find(|step| step.module_kind == kind)
            .expect("prepared step");
        runtime.audio_arena.sample(step.output_buffers[0], 1)
    };

    // No root port is declared; this bus only sets the segment length.
    let mut clock = vec![vec![vec![0.0; FRAMES]]];
    runtime.note_on(60, 100);
    runtime.render_root_outputs(&mut clock);
    assert_eq!(output(&runtime, ModuleKind::Sampler), -0.5);
    runtime.render_root_outputs(&mut clock);
    assert!((output(&runtime, ModuleKind::Convolution) - 0.125).abs() < 1e-6);
}
