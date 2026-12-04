## Context

Issue #6 aligns Trigger with Dandrum's unified kernel graph, port, cable, `poly`-region, named-bus, and capability-discovery model. Since the 6 October 2026 review baseline in `web/trigger/engine/contract.ts`, `dandrum-instrument-session`, `dandrum-trigger-host`, the direct Rust CLAP and VST3 adapters, `parameter-control-interaction` descriptors, and `native-document.mjs` / `native-engine.mjs` have landed. However, key sampler-specific shortcuts still remain in live code:

- `web/trigger/engine/contract.ts` defines a flat `modules[]` list, a single `voicePolicy`, `setTemplate(modules)`, and string-keyed `Modulator`/`Route` fields without scoped graph ownership or capability manifests.
- `web/trigger/engine/voice-defaults.mjs` hardcodes module IDs (`sample`, `lush`, `filter`, `amp`) and fixed modulation IDs (`Amp envelope`, `Amp gain`).
- `web/trigger/engine/domains/instrument.mjs` restricts `setSend` to `['rev', 'dly']` and `addProcessor` to a fixed seven-entry table.
- `web/trigger/shell/routing-model.mjs` mirrors `['rev', 'dly']` and hardcodes `processorChoices`.
- `web/trigger/engine/native-controls.mjs` derives labels and scopes by splitting `parameter.id` on `.` instead of reading structured descriptor metadata.
- `web/trigger/engine/native-document.mjs` compiles only a single `sample_map_player` and a single 2-channel `master` output port, rejecting any modulation, FX chains, or additional buses.
- `src/trigger-host/src/parameters.rs` infers `control_group` by parsing `player.group_<n>_*` port names, and `src/vst3-adapter/src/parameters.rs` maps a fixed 23-entry `IDS` array (`0x1001..0x5005`) for `dandrum.trigger.advanced-drums.v1`.

At the same time, #7 (native vertical slice), #8 (modulation semantics), and #9 (replaceable amplitude assignment) depend on #6 settling stable identities, `poly`-region ownership, and capability metadata without forcing #7 first-sound to wait for complete graph generalisation.

## Goals / Non-Goals

**Goals:** Map Trigger's curated editing model onto standard kernel `GraphDefinition`s, `poly` regions, typed ports, cables, and named buses; establish canonical scoped stable identities and template provenance independent of display names; deliver metadata-driven discovery for module types, parameters, and arbitrary named buses; preserve stable host parameter slots and backward-compatible migration; separate structural patches from compatible presets/assets; and define a clear Minimum Contract Subset so #7, #8, and #9 can proceed cleanly.

**Non-Goals:** Replacing curated musician-facing panels with a universal patch-cable editor, rewriting existing Rust DSP primitives, introducing a graph-wide voice allocator or sampler-only container, exposing every kernel detail in the ordinary view, or blocking #7's first-sound slice on full multi-bus DAW plugin wiring or arbitrary graph authoring.

## Decisions

### 1. Trigger projects standard kernel graphs with optional UI curation metadata

Every Trigger instrument is backed by a standard kernel patch (`GraphDefinition` root with `ports`, `modules`, `connections`, optional `module_definitions`, `assets`, and `preset_surface`). Trigger does not invent a second graph schema. **UI curation metadata placement, accepted by Dan on 4 December 2026:** optional non-DSP UI curation hints (such as group labels, display names, node tree grouping, or layout order) live under `metadata.trigger` inside the patch YAML rather than a sibling sidecar file; they are ignored by DSP/flattening validation, excluded from `preset` files, and travel atomically with structural patch commits in `dandrum-instrument-session`.

| Trigger concept | Kernel graph representation | Ownership / boundary |
|---|---|---|
| Instrument | Root `GraphDefinition` | Owns public root ports, `preset_surface`, shared/bus modules, and `poly` regions |
| Group / Voice Engine | A `poly` node + its wrapped voice `GraphDefinition` (plus optional group mix bus) | Each `poly` node owns an independent allocator, voice limit, steal policy, and voice pool |
| Voice template / modules | Internal `nodes` and `connections` inside the wrapped voice `GraphDefinition` | May wire parallel sources (e.g., `sample_map_player` + oscillator into an `audio_mixer`) and downstream processors |
| Layer / mapping rule | Zone/selector entry within `sample_map_player` (or dedicated per-layer module/gain path) | Layer identity scopes layer parameters and per-layer modulation destinations (#9) |
| Modulator | Kernel module inside `poly` (per-voice) or outside `poly` (shared, forwarded through a `poly` control input port) | Per-voice state cannot leak across voices; shared state runs once per block outside `poly` |
| Insert chain / FX bus | Defined module or module chain outside `poly` connected by typed `audio` cables | Accepts summing multiplicity at mixer/bus inputs |
| Output bus | Root `audio` output port (`direction: output`, `signal: audio`, explicit `channels`) | Binds to host named bus of the same name and channel count |

Representing parallel sources (such as a sample player plus an oscillator) requires no new container: both modules sit inside the wrapped voice `GraphDefinition` and feed a summing `audio_mixer` port before downstream filtering or amplification. Representing two independently configured polyphonic parts requires two sibling `poly` nodes in the root graph (each with its own `definition`, `max_voices`, and `allocation` static arguments and dedicated note `event` input). Preparation validates port signal types, channel counts, single-source versus summing multiplicity, `feedback_delay` cycle boundaries, and `poly` isolation (no direct cable from inside a `poly` region bypassing the `poly` outputs) and rejects violations with structured diagnostics before publication.

Alternative considered: keep Trigger's flat `modules[]` + single `voicePolicy` as a parallel native runtime schema. Rejected because it duplicates graph compilation, cannot express parallel voice branches or multiple `poly` regions, and conflicts with `graph-kernel` and `poly-combinator` specs.

### 2. Canonical scoped stable identities, template provenance, and Minimum Contract Subset

Display names (`name`) are mutable UI labels only. Structural addressing, preset targets, undo operands, modulation routes, and host slots use canonical hierarchical stable identities derived from immutable node/region/layer IDs rather than display text:

- **Root module port / parameter:** `root.<module_id>.<port_name>` (or `alias:<preset_surface_name>` when bound via a declared preset-surface alias)
- **Poly-region module port / parameter:** `poly.<poly_id>.<module_id>.<port_name>`
- **Layer-scoped parameter (for #9 and per-layer modulation):** `poly.<poly_id>.layer.<layer_id>.<param_key>` (e.g., `poly.main.layer.snare_soft.gain`)
- **Voice-amplitude destination (for #9):** `poly.<poly_id>.<amp_module_id>.gain` (template role `voice_amplitude`)
- **Root named bus:** `bus.<root_port_name>`

Each curated template-created entity (such as #9's default envelope module, voice-amplitude assignment, and per-layer `Velocity`-to-layer-gain route) records structural template provenance (`template_id` and `template_role`) alongside its canonical ID. Renaming the entity updates only `name` and leaves its canonical ID, provenance, cables, and host parameter slot intact.

> **Minimum Contract Subset for #7, #8, and #9**
> Downstream P1 issues do not wait on complete Trigger graph authoring. They rely on this bounded subset of #6:
> 1. **#7 (Vertical slice):** Read `CapabilityManifest.features`, `buses`, and `parameters[]` (with `id`, `host_slot`, `value_type`, `unit`, `domain`, `min`, `max`, `default`, `edit_scope`, `update_timing`) from session metadata rather than parsing `parameter.id` strings, while preserving existing `dandrum.trigger.advanced-drums.v1` identities and `master`-bus playback.
> 2. **#8 (Modulation):** Address sources and destinations by canonical scoped ID (`root.*` for shared outside-`poly` modulators, `poly.<poly_id>.*` for per-voice modulators, and `poly.<poly_id>.layer.<layer_id>.<param>` for per-layer targets), enforce destination `domain`, `edit_scope`, `eligibility.modulation`, and `update_timing` (`live` | `next_event` | `preparation`), and respect port multiplicity.
> 3. **#9 (Amplitude assignment):** Bind the replaceable default envelope assignment and per-layer `Velocity` route using canonical IDs and `template_role` (`voice_amplitude`, `layer_velocity_gain`) rather than `'Amp envelope'` or `'Amp gain'`, preserving `update_timing` metadata on envelope Release and layer gain.

Alternative considered: use random UUIDs as public parameter identifiers. Rejected because human-readable deterministic scoped IDs remain inspectable in YAML/presets, survive deterministic flattening, and map cleanly onto existing `dandrum.trigger.advanced-drums.v1` aliases.

### 3. Metadata-driven capability discovery for modules, parameters, and arbitrary named buses

Extend `capability-discovery` and the session projection with a `CapabilityManifest` serialized directly from kernel and host metadata:

- `moduleTypes`: available primitives and loaded defined modules with their category (`primitive` | `defined`), ports (direction, signal type, channel count, multiplicity, control default/range/unit), and static parameter schemas.
- `parameters`: declared public parameters (`preset_surface` entries joined with resolved port/module metadata).
- `buses`: discovered root `audio` output ports (`id`, `name`, `channels`, `direction`), replacing hardcoded `['rev', 'dly']` send tables and `bus.id !== 'main'` rejections.
- `features`: boolean/reason-coded adapter capabilities (e.g., `modulation`, `fx`, `analysis`, `multiPoly`, `arbitraryBuses`) so Trigger disables or explains unsupported actions truthfully instead of exposing inert menus or simulated success.

Trigger's `routing-model.mjs` and `voice-model.mjs` render available buses, sends, processors, and module controls from this manifest. Adding a valid root audio output port (for example `perc_aux` with 2 channels, or a 6-channel bus in kernel tests) causes discovery and the Trigger routing view to expose it without modifying UI routing source code. **Scope of the third named bus proof, accepted by Dan on 4 December 2026:** #6 proves an additional valid named bus beyond `rev`/`dly` (plus non-stereo channel count handling) end-to-end across headless kernel preparation/rendering, session capability discovery, and Trigger's routing UI/adapter, while keeping multi-bus DAW CLAP/VST3 hardware port wiring scoped to #37.

Alternative considered: maintain parallel capability tables in `web/trigger/engine/domains/instrument.mjs` and `native-engine.mjs`. Rejected because dual tables drift immediately whenever kernel primitives or defined modules change.

### 4. Unified parameter metadata, stable host slots, and legacy migration

Unify `PublicParameter` (`src/trigger-host/src/parameters.rs`), `ParameterDescriptor` (`web/trigger/shell/parameter-descriptor.mjs`), and Trigger's `Parameter` DTO on one schema:

- `id`: canonical stable parameter ID (or preserved public alias for existing instruments)
- `host_slot`: immutable numeric plugin slot (`u32`), never reused or renumbered when a parameter is renamed or other parameters are added/removed. **Structural host-slot growth, accepted by Dan on 4 December 2026:** newly added public parameters beyond the 23 established `dandrum.trigger.advanced-drums.v1` slots allocate monotonic persisted `host_slot` IDs (`>= 0x6000`) in patch metadata for headless/session stability, with dynamic DAW host parameter-count rescan (`CLAP_PARAM_RESCAN_ALL` / VST3 `restartComponent(kReloadComponent)` component reload, noting that VST3 has no live in-place parameter-count rescan equivalent to `CLAP_PARAM_RESCAN_ALL`) explicitly capability-flagged so hosts that forbid dynamic parameter-count changes or reloads retain fixed-slot safety.
- `name`: mutable display label
- `value_type`: `float` | `integer` | `enum` | `boolean` (with `enum_values` when `enum`)
- `unit`: physical unit (`Hz`, `dB`, `st`, `ms`, `s`, `%`, `pan`, `ratio`, `normalised`)
- `domain` / `scaling`: `linear` | `log` | `bipolar` | `decibel` | `pan` | `pitch`
- `min`, `max`, `default`, `step`
- `edit_scope`: `instrument` | `group` | `poly_region` | `layer` | `module`
- `eligibility`: `{ automation: bool, modulation: bool, preset: bool }`
- `update_timing`: `live` (per-sample/block active voice update) | `next_event` (latched at next note-on, e.g., `start_offset`) | `preparation` (requires off-audio graph/resource rebuild)

Migration rules:
1. **Established native drums (`dandrum.trigger.advanced-drums.v1`):** Preserve the 23 existing public parameter aliases (`drums.pitch_ratio` .. `drums.open_hat.variation`) and their exact VST3 slots (`0x1001..0x5005`) and CLAP order as an explicit legacy-slot compatibility map while backing each with full unified metadata (including `start_offset` marked `update_timing: 'next_event'` and `eligibility.modulation` per target).
2. **Legacy mock Trigger patches:** Map historic fixed identifiers (`Amp envelope`, `Amp gain`, `sample`, `lush`, `filter`, `amp`, `rev`, `dly`) deterministically to canonical scoped IDs and provenance on projection/migration without mutating stored parameter values or preset compatibility.

Alternative considered: derive `host_slot` by hashing display names or array indices. Hashing display names breaks automation on rename; array indexing shifts every later slot when a module is inserted or removed.

### 5. Structural patch vs. compatible preset/asset separation and failure-safe commits

Preserve `instrument-presets` and `dandrum-instrument-session` ownership:
- Structural edits (adding/removing `poly` regions, modules, cables, named buses, or mapping rules) produce a new structural patch revision prepared off the audio callback. If validation or preparation fails, the accepted patch, active runtime, sounding voices, host slots, and undo/redo history remain intact.
- Compatible preset documents target only declared `preset_surface` aliases and resource static parameters and cannot mutate graph topology.
- Saving and loading preserve canonical identities, template provenance, and `host_slot` bindings across restarts while retaining backward compatibility with existing unframed legacy v2 JSON `SavedState` (`src/trigger-host/tests/fixtures/trigger-v2-state.json`) and v3 `DTRGSTAT` binary-framed portable state payloads (continuing to reject invalid legacy versions such as v1).

## Risks / Trade-offs

- **#6 breadth could stall #7/#8/#9** → Explicitly partition the Minimum Contract Subset in Decision 2 so #7, #8, and #9 proceed on stabilized IDs and metadata without waiting for arbitrary graph editing in the UI.
- **Host parameter-count changes in DAWs** → Preserve existing slots (`0x1001..0x5005`) and never renumber existing slots; allocate monotonic persisted `host_slot` IDs (`>= 0x6000`) for newly added public parameters and keep dynamic DAW host parameter-count rescan capability-flagged so fixed-slot hosts stay safe (accepted 4 December 2026).
- **UI metadata drift between mock and native adapters** → Require both `MockEngine` (or a shared projection layer) and `NativeEngine` to expose the same `CapabilityManifest` and parameter descriptor schema tested against contract fixtures.
- **Non-stereo or arbitrary named buses in plugin adapters** → Kernel, session discovery, and Trigger projection/routing UI support arbitrary channel counts and named buses in #6, while multi-bus DAW CLAP/VST3 hardware port exposure remains explicitly scoped to #37 unless configured at startup (accepted 4 December 2026).

## Migration Plan

1. Verify the accepted #6 design decisions and freeze the Minimum Contract Subset for #7, #8, and #9 before code changes.
2. Extend kernel capability discovery, `GraphDefinition` projection validation, `PublicParameter` metadata, and slot preservation in Rust with failing-then-passing tests.
3. Implement canonical scoped IDs, `CapabilityManifest` projection, legacy mock/native migration, and structural-vs-preset round-trip persistence in `native-document.mjs` / `instrument-session`.
4. Migrate Trigger's `native-controls.mjs`, `routing-model.mjs`, `voice-model.mjs`, and `parameter-descriptor.mjs` to consume discovered metadata, proving a third named bus and truthful capability gating.
5. Map all scenarios in `spec-tests.map`, run full Rust/JS/CTest/coverage verification, and review before archiving #6.

## Open Questions

All three #6 open design decisions were accepted by Dan on 4 December 2026; no open design questions block #6 implementation:
- **Structural host-slot growth:** monotonic persisted `host_slot` IDs (`>= 0x6000`) in patch metadata with dynamic DAW parameter-count rescan capability-flagged so hosts requiring fixed-slot banks retain fixed-slot safety.
- **UI curation metadata placement:** non-DSP Trigger layout/curation hints live under `metadata.trigger` inside the patch YAML (ignored by DSP/flattening validation, excluded from presets, and atomic with structural patches).
- **Third named bus proof scope:** prove an additional named bus beyond `rev`/`dly` (plus non-stereo channel handling) end-to-end across headless kernel preparation/rendering, session capability discovery, and Trigger's routing UI/adapter in #6, keeping multi-bus DAW CLAP/VST3 hardware port wiring scoped to #37.

Cross-issue boundaries remain owned by their respective issues: #8 separately specifies modulation combination domains and velocity response, and #37 owns multi-bus DAW CLAP/VST3 hardware port wiring.
