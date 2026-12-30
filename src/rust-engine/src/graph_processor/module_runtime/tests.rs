use super::*;
use crate::builtins::module_types;
use crate::compiled_patch::{CompiledConstruction, CompiledScriptLanguage};
use crate::kernel::document::load_kernel_patch_str;
use crate::patch::RenderSettings;
use crate::preparation::{PreparedKernelInstrument, prepare_kernel_patch};
use crate::sample::PreparedSamplerAssets;

/// Registered kinds whose `bind` reads compiled construction data.
const CONSTRUCTION_DEPENDENT_KINDS: &[ModuleKind] = &[
    ModuleKind::Noise,
    ModuleKind::Drift,
    ModuleKind::CurveMapper,
    ModuleKind::CompensationDelay,
    ModuleKind::FeedbackDelay,
    ModuleKind::Oscillator,
    ModuleKind::Filter,
    ModuleKind::DynamicsProcessor,
    ModuleKind::EnvelopeFollower,
    ModuleKind::Echo,
    ModuleKind::Reverb,
    ModuleKind::EventFilter,
    ModuleKind::Decay,
    ModuleKind::SamplePlayer,
    ModuleKind::SampleSlicer,
    ModuleKind::SampleMapPlayer,
    ModuleKind::SpectralProcessor,
    ModuleKind::Script,
];

const SAMPLE_RATE_HZ: u32 = 48_000;

const BLOCK_FRAMES: u32 = 4;

fn prepared_patch() -> PreparedKernelInstrument {
    let yaml = format!(
        "ports:\n  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: source.audio }}\nmodules:\n  - {{ id: source, type: {} }}\nconnections: []\n",
        module_types::NOISE
    );
    let settings = RenderSettings {
        sample_rate_hz: SAMPLE_RATE_HZ,
        block_size_frames: BLOCK_FRAMES,
        duration_frames: u64::from(BLOCK_FRAMES),
    };
    let patch = load_kernel_patch_str(&yaml).expect("single-node patch loads");
    prepare_kernel_patch(&patch, &settings).expect("single-node patch prepares")
}

fn compiled_node() -> CompiledNode {
    prepared_patch().compiled_patch().nodes()[0].clone()
}

/// The message of the panic with which `kind` refuses to bind `node`, if it does.
fn bind_refusal(kind: ModuleKind, node: &CompiledNode) -> Option<String> {
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        (module_runtime(kind).bind)(&ModuleBindContext {
            node,
            sample_rate: SAMPLE_RATE_HZ as f32,
            sampler_assets: &PreparedSamplerAssets::empty(),
            event_queue_capacity: 1,
        });
    }))
    .err()?;
    let message = panic
        .downcast_ref::<String>()
        .expect("bind panics with a message");
    Some(message.clone())
}

fn bind_panic_message(kind: ModuleKind, node: &CompiledNode) -> String {
    bind_refusal(kind, node).expect("the kind must refuse this construction")
}

/// Every other renderable kind must bind without construction data, so a new
/// kind that reads some fails here until it is listed.
#[test]
fn registered_kinds_reject_mismatched_construction_data() {
    let mut node = compiled_node();
    node.construction = CompiledConstruction::None;
    for kind in every_kind().filter(|kind| kind.is_render_supported()) {
        let refusal = bind_refusal(kind, &node);
        let dependent = CONSTRUCTION_DEPENDENT_KINDS.contains(&kind);
        assert_eq!(refusal.is_some(), dependent, "{kind:?}: {refusal:?}");
        if let Some(message) = refusal {
            assert!(
                message.contains("module source has mismatched construction data"),
                "{kind:?}: {message}"
            );
        }
    }
}

#[test]
fn script_bind_names_the_node_whose_source_does_not_compile() {
    let mut node = compiled_node();
    node.construction = CompiledConstruction::Script {
        language: CompiledScriptLanguage::Rhai,
        source: "fn process(".to_string(),
    };
    let message = bind_panic_message(ModuleKind::Script, &node);
    assert!(
        message.contains("script module source failed to prepare"),
        "{message}"
    );
}

/// Lists every kind once; the wildcard-free match makes an omitted variant a
/// compile error, so a new kind cannot escape the checks that use the list.
macro_rules! every_module_kind {
    ($($kind:ident),+ $(,)?) => {{
        const _: fn(ModuleKind) = |kind| match kind {
            $(ModuleKind::$kind => {})+
        };
        [$(ModuleKind::$kind),+]
    }};
}

fn every_kind() -> impl Iterator<Item = ModuleKind> {
    every_module_kind![
        MidiInput,
        AudioOutput,
        Oscillator,
        Gain,
        AudioMixer,
        ControlMixer,
        ControlMultiply,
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
        SemitonesToRatio,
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
        AccentSweep,
        Drift,
        Decay,
        ControlToAudio,
        CompensationDelay,
        FeedbackDelay,
        Poly,
        VoiceIntrinsics,
    ]
    .into_iter()
}

/// Compilation asks the kind, preparation asks the registry; a kind on which
/// they disagree would compile and then fail to bind, or never compile.
#[test]
fn only_retired_kinds_are_registered_without_a_renderer() {
    for kind in every_kind() {
        let retired = std::ptr::eq(module_runtime(kind), &retired_delay::RUNTIME);
        assert_eq!(
            retired,
            !kind.is_render_supported(),
            "{kind:?}: ModuleKind::is_render_supported and module_runtime disagree"
        );
    }
}

#[test]
fn retired_delay_kinds_are_refused_by_every_graph() {
    let plan = crate::graph_processor::render_plan::RenderPlan::from_compiled_patch(
        prepared_patch().compiled_patch(),
        BLOCK_FRAMES as usize,
        1,
        1,
    );
    let step = &plan.global_steps[0];
    let runtime = module_runtime(ModuleKind::BlockDelay);
    assert!(!(runtime.supports_root_step)(step));
    assert!(!(runtime.supports_poly_child_step)(step));
    let message = bind_panic_message(ModuleKind::BlockDelay, &compiled_node());
    assert!(
        message.contains("module source has no renderer"),
        "{message}"
    );
}
