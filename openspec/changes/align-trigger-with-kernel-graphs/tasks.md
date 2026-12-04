## 1. Confirm open decisions, minimum contract, and legacy inventory

- [ ] 1.1 Verify the accepted design decisions (monotonic persisted host slots >= 0x6000 with capability-flagged DAW rescan, metadata.trigger placement in patch YAML, and headless+UI scope of the 3rd named bus proof) and freeze the Minimum Contract Subset against #7, #8, and #9 before starting code changes.
- [ ] 1.2 Inventory every sampler-specific shortcut and hardcoded ID branch across `web/trigger/engine/contract.ts`, `voice-defaults.mjs`, `domains/instrument.mjs`, `native-controls.mjs`, `native-document.mjs`, `web/trigger/shell/routing-model.mjs`, `src/trigger-host/src/parameters.rs`, and `src/vst3-adapter/src/parameters.rs`; record the 23 established `dandrum.trigger.advanced-drums.v1` compatibility slot mappings (`0x1001..0x5005`) and mock migration fixtures.

## 2. Kernel capability discovery, metadata, and graph validation

- [ ] 2.1 Write failing Rust unit tests for sample+oscillator parallel voice compilation inside `poly`, two independent sibling `poly` regions, shared outside-`poly` vs per-voice inside-`poly` modulator ownership, invalid port/channel/multiplicity/`feedback_delay`/`poly`-escape rejection, arbitrary and non-stereo named bus discovery/rendering, `metadata.trigger` schema acceptance alongside DSP/flattening validation immunity, and rich parameter metadata (`host_slot`, `value_type`, `unit`, `domain`, `edit_scope`, `eligibility`, `update_timing`).
- [ ] 2.2 Extend `schema/patch.schema.yaml`, Rust kernel capability discovery, and `preset_surface` / `PublicParameter` descriptors in `src/rust-engine/src/kernel.rs`, `src/rust-engine/src/kernel/document.rs`, and `src/trigger-host/src/parameters.rs` with `metadata.trigger`, unified metadata, root named-bus enumeration, and immutable persisted `host_slot` preservation (preserving `0x1001..0x5005` for `dandrum.trigger.advanced-drums.v1` and monotonic `>= 0x6000` slots).
- [ ] 2.3 Verify all Rust kernel, preparation, `dandrum-instrument-session`, and `dandrum-trigger-host` tests pass with strict diagnostics on invalid graphs and exact slot preservation across renames and structural additions.

## 3. Trigger projection, scoped identities, migration, and persistence

- [ ] 3.1 Write failing JS/native-document/session tests for canonical scoped identities, rename independence, template provenance (`voice_amplitude` and `layer_velocity_gain` hooks for #9), deterministic migration of historic mock IDs (`Amp envelope`, `Amp gain`, `rev`, `dly`) and `dandrum.trigger.advanced-drums.v1` patches, `metadata.trigger` atomic session persistence and exclusion from preset files, patch/preset separation, and undo/redo + failure rollback.
- [ ] 3.2 Implement `CapabilityManifest`, canonical scoped identities, template provenance, `metadata.trigger` atomic session handling (excluded from preset exports), and legacy migration in `web/trigger/engine/contract.ts`, `native-document.mjs`, `native-engine.mjs`, and `dandrum-instrument-session` / `dandrum-trigger-host` state codecs while keeping backward compatibility with unframed v2 JSON `SavedState` (`src/trigger-host/tests/fixtures/trigger-v2-state.json`) and v3 `DTRGSTAT` portable fixtures (and rejecting invalid v1 payloads).
- [ ] 3.3 Pass projection round-trip, migration, patch-vs-preset, failure rollback, and save/reopen persistence tests without leaking display-name dependencies.

## 4. Capability-driven Trigger UI controls and routing

- [ ] 4.1 Write failing Trigger UI and adapter tests proving curated controls bind via parameter metadata (without splitting `parameter.id`), `next_event` parameters such as `start_offset` do not claim live mid-voice seek, an additional valid named bus beyond `rev`/`dly` renders and routes without UI routing code changes, and unsupported capabilities are disabled with an explanation.
- [ ] 4.2 Refactor `web/trigger/engine/native-controls.mjs`, `web/trigger/engine/domains/instrument.mjs`, `web/trigger/engine/voice-defaults.mjs`, `web/trigger/shell/routing-model.mjs`, `web/trigger/shell/voice-model.mjs`, and `web/trigger/shell/parameter-descriptor.mjs` to consume `CapabilityManifest` and unified parameter descriptors; pass all focused JS/Playwright tests.

## 5. Verify and deliver the accepted change

- [ ] 5.1 Map every added or modified scenario to a proving test in `spec-tests.map`, remove any `todo` entries for this change's scenarios, and run focused and affected Rust, JS, C++, CTest, coverage, strict OpenSpec validation, and `scripts/check-spec-coverage` checks plus a covered refactoring review; document any bounded gap.
- [ ] 5.2 Obtain independent high-capability completion review on the exact candidate, run any authorized post-session mutation check on the verified snapshot, then publish and update issue #6, Epic #5, and the canonical session handoff under repository gates.
