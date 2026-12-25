use super::*;
use crate::builtins::module_types;
use crate::compiled_patch::CompiledConstruction;
use crate::kernel::document::load_kernel_patch_str;
use crate::patch::RenderSettings;
use crate::preparation::prepare_kernel_patch;

/// Registered kinds whose `bind` reads compiled construction data.
const CONSTRUCTION_DEPENDENT_KINDS: &[ModuleKind] = &[
    ModuleKind::Noise,
    ModuleKind::CurveMapper,
    ModuleKind::CompensationDelay,
    ModuleKind::Oscillator,
];

const SAMPLE_RATE_HZ: u32 = 48_000;

fn compiled_node() -> CompiledNode {
    let yaml = format!(
        "ports:\n  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: source.audio }}\nmodules:\n  - {{ id: source, type: {} }}\nconnections: []\n",
        module_types::NOISE
    );
    let settings = RenderSettings {
        sample_rate_hz: SAMPLE_RATE_HZ,
        block_size_frames: 4,
        duration_frames: 4,
    };
    let patch = load_kernel_patch_str(&yaml).expect("single-node patch loads");
    let prepared = prepare_kernel_patch(&patch, &settings).expect("single-node patch prepares");
    prepared.compiled_patch().nodes()[0].clone()
}

#[test]
fn registered_kinds_reject_mismatched_construction_data() {
    let mut node = compiled_node();
    node.construction = CompiledConstruction::None;
    for &kind in CONSTRUCTION_DEPENDENT_KINDS {
        let runtime = module_runtime(kind).expect("construction-dependent kind is registered");
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (runtime.bind)(&ModuleBindContext {
                node: &node,
                sample_rate: SAMPLE_RATE_HZ as f32,
            });
        }))
        .expect_err(&format!("{kind:?} must reject another kind's construction"));
        let message = panic
            .downcast_ref::<String>()
            .expect("mismatch panics with a message");
        assert!(
            message.contains("module source has mismatched construction data"),
            "{kind:?}: {message}"
        );
    }
}

/// Renderable kinds that still use the legacy matches. This list only shrinks:
/// a new primitive belongs in [`module_runtime`] from the start.
const LEGACY_UNMIGRATED_KINDS: &[ModuleKind] = &[
    ModuleKind::MidiInput,
    ModuleKind::AudioOutput,
    ModuleKind::Adsr,
    ModuleKind::Lfo,
    ModuleKind::Filter,
    ModuleKind::Script,
    ModuleKind::Sampler,
    ModuleKind::SamplePlayer,
    ModuleKind::SampleSlicer,
    ModuleKind::SampleMapPlayer,
    ModuleKind::NoteToRate,
    ModuleKind::DynamicsProcessor,
    ModuleKind::Convolution,
    ModuleKind::Echo,
    ModuleKind::Reverb,
    ModuleKind::FrequencySplitter,
    ModuleKind::SpectralProcessor,
    ModuleKind::Impulse,
    ModuleKind::NoteToControl,
    ModuleKind::EventFilter,
    ModuleKind::EnvelopeFollower,
    ModuleKind::Slew,
    ModuleKind::Decay,
    ModuleKind::ControlToAudio,
    ModuleKind::FeedbackDelay,
    ModuleKind::Poly,
    ModuleKind::VoiceIntrinsics,
];

/// Lists every kind once; the wildcard-free match makes an omitted variant a
/// compile error, so a new kind cannot escape the ratchet below.
macro_rules! every_module_kind {
    ($($kind:ident),+ $(,)?) => {{
        const _: fn(ModuleKind) = |kind| match kind {
            $(ModuleKind::$kind => {})+
        };
        [$(ModuleKind::$kind),+]
    }};
}

#[test]
fn every_renderable_kind_is_registered_or_explicitly_legacy() {
    let kinds = every_module_kind![
        MidiInput,
        AudioOutput,
        Oscillator,
        Gain,
        AudioMixer,
        ControlMixer,
        Adsr,
        Lfo,
        Filter,
        AudioDelayOneSample,
        BlockDelay,
        ControlDelay,
        Script,
        Sampler,
        SamplePlayer,
        SampleSlicer,
        SampleMapPlayer,
        NoteToRate,
        DynamicsProcessor,
        Saturator,
        Convolution,
        Echo,
        Reverb,
        FrequencySplitter,
        SpectralProcessor,
        Noise,
        Impulse,
        Multiply,
        NoteToControl,
        EventFilter,
        EnvelopeFollower,
        CurveMapper,
        Slew,
        Decay,
        ControlToAudio,
        CompensationDelay,
        FeedbackDelay,
        Poly,
        VoiceIntrinsics,
    ];
    let violations: Vec<String> = kinds
        .into_iter()
        .filter_map(|kind| {
            let registered = module_runtime(kind).is_some();
            let legacy = LEGACY_UNMIGRATED_KINDS.contains(&kind);
            match (registered, legacy) {
                (true, true) => Some(format!(
                    "{kind:?} is registered in module_runtime, so remove it from LEGACY_UNMIGRATED_KINDS"
                )),
                (false, false) if kind.is_render_supported() => Some(format!(
                    "{kind:?} is renderable but has no module_runtime entry; register it (see the recipe in module_runtime.rs)"
                )),
                _ => None,
            }
        })
        .collect();
    assert!(
        violations.is_empty(),
        "module runtime registry rule broken:\n{}",
        violations.join("\n")
    );
}
