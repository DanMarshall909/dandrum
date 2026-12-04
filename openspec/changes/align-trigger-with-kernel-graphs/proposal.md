## Why

Trigger's current React contract (`web/trigger/engine/contract.ts`), mock domains (`voice-defaults.mjs`, `domains/instrument.mjs`), and native document compiler (`native-document.mjs`) encode sampler-specific assumptions: a single flat `modules[]` list, a single `voicePolicy`, hardcoded `rev`/`dly` send buses, a fixed seven-entry processor table, string-split parameter parsing in `native-controls.mjs`, a single `sample_map_player` and `master`-only native compiler, and a fixed 23-slot VST3 parameter table in `src/vst3-adapter/src/parameters.rs`. Meanwhile, Dandrum's kernel already provides recursive `GraphDefinition`s, typed ports, summing multiplicity, bounded `poly` regions, named host buses, `preset_surface`, and metadata-driven capability discovery. Issue #6 aligns Trigger as a curated editor over that existing kernel model and defines the minimum stable identity, capability, and `poly`-ownership contract required to unblock #7, #8, and #9.

## What Changes

- Define the Trigger-to-kernel graph projection mapping instruments, groups, defined modules, parallel voice paths (such as sample plus oscillator), sibling `poly` regions, layers, shared versus per-voice instances, and named buses onto standard kernel graphs without introducing sampler-only engine containers.
- Define canonical scoped stable identities and template provenance (including voice-amplitude and layer-gain targets needed by #9) decoupled from mutable display names, plus migration for historic mock identifiers and the 23 established `dandrum.trigger.advanced-drums.v1` native parameter slots.
- Extend capability discovery and parameter metadata across the kernel, `dandrum-trigger-host`, and Trigger (`valueType`/enum, `unit`, `domain`/`scaling`, `bounds`/`default`, `editScope`, `automation`/`modulation`/`preset` eligibility, `updateTiming` as `live`, `next_event`, or `preparation`, and stable `host_slot`), discovering available module types, public parameters, and arbitrary named buses with their channel counts without UI routing code edits.
- Bind Trigger's curated controls and routing panels through discovered metadata, disabling or explaining unsupported capabilities instead of simulating native acceptance.
- Preserve failure-safe prepared edits, bounded undo/redo through `dandrum-instrument-session`, and strict separation between structural patch graphs and compatible preset values or sample assets.

## Capabilities

### New Capabilities

- `trigger-kernel-projection`: Trigger-to-kernel graph projection, scoped stable identities, template provenance, multi-`poly` and parallel-source ownership, parameter/slot stability, legacy migration, and patch/preset separation.

### Modified Capabilities

- `capability-discovery`: Extend shared discovery metadata with parameter runtime/presentation attributes (`unit`, `domain`/`scaling`, `value_type`, `edit_scope`, eligibility, `update_timing`, `host_slot`) and root named-bus discovery.
- `trigger-react-shell`: Bind curated controls, processor/module choices, and bus routing through discovered capability and parameter metadata instead of hardcoded tables.
- `trigger-native-webview`: Project general kernel graphs, multiple `poly` regions, discovered named buses, and capability metadata through the native adapter while rejecting unsupported operations without simulated publication.

## Impact

- Kernel discovery, schema, and document surface (`schema/patch.schema.yaml`, `src/rust-engine/src/kernel.rs`, `src/rust-engine/src/kernel/document.rs`, `src/rust-engine/src/preparation.rs`).
- Trigger host and plugin parameter/state boundaries (`src/trigger-host/src/parameters.rs`, `src/trigger-host/src/state.rs`, `src/vst3-adapter/src/parameters.rs`, `src/clap-adapter/src/trigger.rs`, `src/instrument-session/src/lib.rs`).
- Trigger contract, projection, native compiler, and curated UI models (`web/trigger/engine/contract.ts`, `native-document.mjs`, `native-engine.mjs`, `native-controls.mjs`, `domains/instrument.mjs`, `voice-defaults.mjs`, `web/trigger/shell/routing-model.mjs`, `web/trigger/shell/voice-model.mjs`, `web/trigger/shell/parameter-descriptor.mjs`).
- Rust, JavaScript, and native host tests; unblocks #7 (minimum identity/capability vertical slice), #8 (modulation scope, domains, combination, and timing), and #9 (Task 1.1 stable voice-amplitude, layer-gain, and template provenance contracts). No second voice allocator or DSP primitive rewrite is introduced.
