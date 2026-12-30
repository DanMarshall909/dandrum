//! The per-kind runtime registry: one entry per built-in DSP primitive.
//!
//! [`module_runtime`] is the single lookup from a [`ModuleKind`] to everything
//! the production kernel path needs from a primitive: which prepared step
//! shapes it can render, and how to bind its state into an executor. It is
//! consulted only while preparing; the audio callback calls the bound
//! [`PreparedStepExecutor`] and never looks at the kind again.
//!
//! # How to add a primitive
//!
//! For a primitive `Foo` (`foo` in snake case), touch these places in order:
//!
//! 1. `builtins/module_types.rs`: a `FOO` name constant.
//! 2. `builtins/module_kind.rs`: a `ModuleKind::Foo` variant and its `from_str`
//!    arm.
//! 3. `graph/builtin_ports.rs`: a constant for each port name that does not
//!    have one yet.
//! 4. `kernel/builtins.rs`: the definition, with its ports, static parameters
//!    and latency; `kernel/builtins/tests.rs` lists every definition name.
//! 5. `compiled_patch.rs`, only if `foo` has static arguments: a
//!    [`CompiledConstruction`](crate::compiled_patch::CompiledConstruction)
//!    variant and its arm in `construction_from_static_values`. Samples and
//!    impulse responses are resolved in `preparation.rs`.
//! 6. `graph_processor/modules/foo.rs`, declared in `modules.rs`: the executor
//!    and a `RUNTIME`. Copy `noise.rs` (state and a static argument),
//!    `saturator.rs` (stateless) or `impulse.rs` (events, different root and
//!    poly shapes). Report a wrong construction with
//!    [`ModuleBindContext::construction_mismatch`].
//! 7. [`module_runtime`]: the arm for `Foo`, which the compiler demands.
//! 8. `module_runtime/tests.rs`: `every_kind`, which the compiler demands, and
//!    `CONSTRUCTION_DEPENDENT_KINDS` if step 5 applied, which a test demands.
//! 9. The guards: `modules/foo.rs` in `tests/cmake/RealtimeCallbackSafety.cmake`
//!    and as `strict` in `coverage-allowlist.txt`.
//!
//! The test-only legacy renderer (`state.rs`, `dispatch.rs`, the step functions
//! in `realtime_graph_processor.rs`) needs no change: it does not render new
//! kinds. Test through `RealtimeGraphProcessor::render_root_buses` in
//! `realtime_allocation_tests.rs`: known signed output, zero allocations, reset,
//! and a stolen poly voice restarting if `foo` has state.
//!
//! Rules for the executor:
//!
//! - Allocate only in `bind`. A kind that must allocate while rendering sets
//!   `offline_only` and the realtime path refuses it, as `script.rs` does.
//! - Realtime sources may not size or plan transforms. Do that in the compiled
//!   construction and bind the result, as `spectral_processor.rs` does.
//! - A kind that cannot render inside a voice uses [`rejected_inside_poly`], and
//!   preparation then names the child module.
//! - If `bind` needs a value [`ModuleBindContext`] lacks, add the field there and
//!   fill it in `bind_prepared_step_executors`.

#[cfg(test)]
use super::modules::audio_output;
use super::modules::{
    accent_sweep, adsr, audio_mixer, compensation_delay, control_mixer, control_multiply,
    control_to_audio, convolution, curve_mapper, decay, drift, dynamics_processor, echo,
    envelope_follower, event_filter, feedback_delay, filter, frequency_splitter, gain, impulse,
    lfo, midi_input, multiply, noise, note_to_control, note_to_rate, oscillator, poly,
    retired_delay, reverb, sample_map_player, sample_player, sample_slicer, sampler, saturator,
    script, semitones_to_ratio, slew, spectral_processor, voice_intrinsics,
};
use super::realtime_graph_processor::PreparedStepExecutor;
use super::render_plan::RenderStep;
use crate::builtins::module_kind::ModuleKind;
use crate::compiled_patch::CompiledNode;
use crate::sample::PreparedSamplerAssets;

/// Everything a primitive may read while it prepares one executor.
pub(super) struct ModuleBindContext<'a> {
    pub(super) node: &'a CompiledNode,
    pub(super) sample_rate: f32,
    /// Assets keyed by module id, for nodes compiled without a resource.
    pub(super) sampler_assets: &'a PreparedSamplerAssets,
    /// Most events one block can deliver to the executor through one queue.
    pub(super) event_queue_capacity: usize,
}

impl ModuleBindContext<'_> {
    /// Report a node whose compiled construction belongs to another kind.
    pub(super) fn construction_mismatch(&self) -> ! {
        panic!(
            "{} module {} has mismatched construction data",
            self.node.module_type,
            self.node.id.as_str()
        )
    }
}

/// One primitive's preparation-time entry points. Processing, events and reset
/// belong to the [`PreparedStepExecutor`] that `bind` returns.
pub(super) struct ModuleRuntime {
    /// Whether the kernel can render this port shape in the root graph.
    pub(super) supports_root_step: fn(&RenderStep) -> bool,
    /// The same question inside a poly voice, where some kinds differ.
    pub(super) supports_poly_child_step: fn(&RenderStep) -> bool,
    /// Whether the executor allocates, so that only offline rendering may run
    /// it. The realtime path refuses a graph containing such a kind.
    pub(super) offline_only: bool,
    /// Allocate fresh state and move it into an executor.
    pub(super) bind: fn(&ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor>,
}

/// Shape rule of a kind that only renders in the root graph.
pub(super) fn rejected_inside_poly(_: &RenderStep) -> bool {
    false
}

/// The entry of `kind`. The match has no wildcard, so a new [`ModuleKind`] does
/// not compile until it is registered here.
pub(super) fn module_runtime(kind: ModuleKind) -> &'static ModuleRuntime {
    match kind {
        ModuleKind::Noise => &noise::RUNTIME,
        ModuleKind::Saturator => &saturator::RUNTIME,
        ModuleKind::SemitonesToRatio => &semitones_to_ratio::RUNTIME,
        ModuleKind::Gain => &gain::RUNTIME,
        ModuleKind::Multiply => &multiply::RUNTIME,
        ModuleKind::AudioMixer => &audio_mixer::RUNTIME,
        ModuleKind::ControlMixer => &control_mixer::RUNTIME,
        ModuleKind::ControlMultiply => &control_multiply::RUNTIME,
        ModuleKind::CurveMapper => &curve_mapper::RUNTIME,
        ModuleKind::CompensationDelay => &compensation_delay::RUNTIME,
        ModuleKind::Oscillator => &oscillator::RUNTIME,
        ModuleKind::Lfo => &lfo::RUNTIME,
        ModuleKind::Slew => &slew::RUNTIME,
        ModuleKind::AccentSweep => &accent_sweep::RUNTIME,
        ModuleKind::Drift => &drift::RUNTIME,
        ModuleKind::Filter => &filter::RUNTIME,
        ModuleKind::DynamicsProcessor => &dynamics_processor::RUNTIME,
        ModuleKind::EnvelopeFollower => &envelope_follower::RUNTIME,
        ModuleKind::FrequencySplitter => &frequency_splitter::RUNTIME,
        ModuleKind::Echo => &echo::RUNTIME,
        ModuleKind::Reverb => &reverb::RUNTIME,
        ModuleKind::EventFilter => &event_filter::RUNTIME,
        ModuleKind::Adsr => &adsr::RUNTIME,
        ModuleKind::Decay => &decay::RUNTIME,
        ModuleKind::Impulse => &impulse::RUNTIME,
        ModuleKind::NoteToControl => &note_to_control::RUNTIME,
        ModuleKind::NoteToRate => &note_to_rate::RUNTIME,
        ModuleKind::MidiInput => &midi_input::RUNTIME,
        ModuleKind::Convolution => &convolution::RUNTIME,
        ModuleKind::Sampler => &sampler::RUNTIME,
        ModuleKind::SamplePlayer => &sample_player::RUNTIME,
        ModuleKind::SampleSlicer => &sample_slicer::RUNTIME,
        ModuleKind::ControlToAudio => &control_to_audio::RUNTIME,
        ModuleKind::FeedbackDelay => &feedback_delay::RUNTIME,
        ModuleKind::SampleMapPlayer => &sample_map_player::RUNTIME,
        ModuleKind::SpectralProcessor => &spectral_processor::RUNTIME,
        ModuleKind::Script => &script::RUNTIME,
        ModuleKind::VoiceIntrinsics => &voice_intrinsics::RUNTIME,
        ModuleKind::Poly => &poly::RUNTIME,
        #[cfg(test)]
        ModuleKind::AudioOutput => &audio_output::RUNTIME,
        ModuleKind::AudioDelayOneSample | ModuleKind::BlockDelay | ModuleKind::ControlDelay => {
            &retired_delay::RUNTIME
        }
    }
}

#[cfg(test)]
mod tests;
