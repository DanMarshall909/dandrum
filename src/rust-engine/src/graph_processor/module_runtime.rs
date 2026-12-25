//! The per-kind runtime registry: one entry per built-in DSP primitive.
//!
//! [`module_runtime`] is the single lookup from a [`ModuleKind`] to everything
//! the production kernel path needs from a primitive: which prepared step
//! shapes it can render, and how to bind its state into an executor. It is
//! consulted only while preparing; the audio callback calls the bound
//! [`PreparedStepExecutor`] and never looks at the kind again.
//!
//! # Migration recipe
//!
//! Moves one primitive, `Foo` (`foo` in snake case), without changing
//! behaviour. `modules/noise.rs` (state and static arguments) and
//! `modules/saturator.rs` (stateless) are the worked examples. `RGP` is
//! `realtime_graph_processor.rs`.
//!
//! 1. **Pin behaviour first.** A test must assert known signed output values
//!    for `foo` through `RealtimeGraphProcessor::render_root_outputs` or
//!    `render_root_buses` with zero allocations, plus a stolen poly voice
//!    restarting if `foo` has state. Add what is missing to
//!    `realtime_allocation_tests.rs`, see it pass, and commit it on its own.
//! 2. **Create `modules/foo.rs`** and add `pub(super) mod foo;` to `modules.rs`.
//! 3. **Move the executor.** Cut `FooStepExecutor` and its impl from RGP into
//!    `modules/foo.rs` unchanged. A kind bound to `GenericStepExecutor` has none:
//!    write one whose `execute` is the body of its `execute_foo_step`. Leave the
//!    DSP function itself in `arena_processing.rs`.
//! 4. **Write `supports_step`** from the kind's arm in RGP
//!    `render_plan_supports_root_buses`, or `is_channel_arena_supported` if it
//!    has no arm there. Compare with `polyphony.rs`
//!    `is_poly_child_arena_supported`; a kind with no arm in either that function
//!    or `is_channel_arena_supported` is rejected inside poly. If the rules
//!    differ, write a second function for `supports_poly_child_step`, or use
//!    [`rejected_inside_poly`] for a root-only kind. Then
//!    delete the kind's arms from all three tables.
//! 5. **Write `bind`** from the kind's arm in `state.rs`
//!    `PerModuleState::from_kind`, building `FooStepExecutor` directly. Report a
//!    wrong `CompiledConstruction` with [`ModuleBindContext::construction_mismatch`]
//!    and add the kind to `CONSTRUCTION_DEPENDENT_KINDS` in
//!    `module_runtime/tests.rs`. If `bind` needs a value [`ModuleBindContext`]
//!    lacks, add that field here and fill it in RGP `bind_prepared_step_executors`.
//! 6. **Register it**: declare `RUNTIME` in `modules/foo.rs`, add the arm to
//!    [`module_runtime`], and delete the kind from `LEGACY_UNMIGRATED_KINDS` in
//!    `module_runtime/tests.rs`.
//! 7. **Fence the legacy leftovers.** The test-only legacy renderer still needs
//!    these, so mark each `#[cfg(test)]`; they retire with the legacy path:
//!    - `state.rs`: the `PerModuleState::Foo` variant and its `from_kind` arm
//!      (and any import only they use);
//!    - `arena_processing.rs`: `process_foo`, if it takes `PerModuleState`;
//!    - RGP: `execute_foo_step` and its arm in `resolve_step_processor`.
//!
//!    Where kinds share an arm, a state variant or a step function, split the arm
//!    and fence only this kind's part; fence what is shared (including a
//!    `*_step_processor!` macro) together with its last user. When the last
//!    unfenced use of a `from_kind` import or parameter goes, fence the import
//!    or allow the parameter outside tests.
//!
//!    Then add the kind to the registered-kinds arm that ends each of those
//!    exhaustive matches: `from_kind` and `resolve_step_processor`
//!    (`#[cfg(not(test))]`), and the state match in
//!    `bind_prepared_step_executors` (`#[cfg(test)]`, replacing its old arm).
//! 8. **Update the guards**: list `modules/foo.rs` in
//!    `tests/cmake/RealtimeCallbackSafety.cmake` and as `strict` in
//!    `coverage-allowlist.txt`. Lines moved within `polyphony.rs` also move its
//!    `allow` entries there.
//! 9. **Format** only the files the move touches; `rustfmt` follows `mod`
//!    declarations and `arena_processing.rs` is not rustfmt-clean, so never run
//!    it on `lib.rs` or `mod.rs`, and check `git diff` for unrelated changes.
//! 10. **Verify** with the full test suite, `clippy --all-targets` (it also
//!     builds the non-test library, where dead legacy code is an error),
//!     `scripts/check-rust-coverage` and the realtime safety script.
//!
//! Stop and ask rather than improvise if a step does not fit the primitive.

#[cfg(test)]
use super::modules::audio_output;
use super::modules::{
    adsr, audio_mixer, compensation_delay, control_mixer, control_to_audio, convolution,
    curve_mapper, decay, dynamics_processor, echo, envelope_follower, event_filter, feedback_delay,
    filter, frequency_splitter, gain, impulse, lfo, midi_input, multiply, noise, note_to_control,
    note_to_rate, oscillator, poly, retired_delay, reverb, sample_map_player, sample_player,
    sample_slicer, sampler, saturator, script, slew, spectral_processor, voice_intrinsics,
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
        ModuleKind::Gain => &gain::RUNTIME,
        ModuleKind::Multiply => &multiply::RUNTIME,
        ModuleKind::AudioMixer => &audio_mixer::RUNTIME,
        ModuleKind::ControlMixer => &control_mixer::RUNTIME,
        ModuleKind::CurveMapper => &curve_mapper::RUNTIME,
        ModuleKind::CompensationDelay => &compensation_delay::RUNTIME,
        ModuleKind::Oscillator => &oscillator::RUNTIME,
        ModuleKind::Lfo => &lfo::RUNTIME,
        ModuleKind::Slew => &slew::RUNTIME,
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
