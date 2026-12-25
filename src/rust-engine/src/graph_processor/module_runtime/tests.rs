use super::*;
use crate::builtins::module_types;
use crate::compiled_patch::CompiledConstruction;
use crate::kernel::document::load_kernel_patch_str;
use crate::patch::RenderSettings;
use crate::preparation::prepare_kernel_patch;

/// Registered kinds whose `bind` reads compiled construction data.
const CONSTRUCTION_DEPENDENT_KINDS: &[ModuleKind] = &[ModuleKind::Noise];

fn compiled_node() -> CompiledNode {
    let yaml = format!(
        "ports:\n  - {{ name: master, direction: output, signal: audio, channels: 1, maps_from: source.audio }}\nmodules:\n  - {{ id: source, type: {} }}\nconnections: []\n",
        module_types::NOISE
    );
    let settings = RenderSettings {
        sample_rate_hz: 48_000,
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
            (runtime.bind)(&ModuleBindContext { node: &node });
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
