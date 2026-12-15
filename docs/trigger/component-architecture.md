# Trigger & DanDrum — Component & Extensibility Architecture

> **Status:** Living architectural companion to [Product & UX Vision](product-ux-vision.md) — defines how Trigger and DanDrum stay composable, extensible, and free of monolithic coupling across all four audio (`D5`) and UI (`D8`) altitudes.

---

## 1. Architectural Baseline Audit (December 2026)

### What Is Solid and Preserved

- **Unified kernel graph model (`src/rust-engine/src/kernel/`):** Typed `audio`, `control`, and `event` ports, `poly` regions, named buses, `feedback_delay` boundaries, latency balancing (`kernel/latency.rs`), and capability discovery (`kernel/capability.rs`).
- **Allocation-free realtime audio engine (`src/rust-engine/src/graph_processor/`):** Prepared runtime transfers cleanly to the audio callback, backed by `1,119` passing Rust unit tests and strict coverage enforcement.
- **Persistent JUCE-free session authority (`src/instrument-session/`):** Host-independent document/patch revisions, atomic activation leases, and editor-lifetime isolation (`clap-adapter`, `vst3-adapter`, `trigger-host`).
- **Strict UI-to-engine isolation (`web/trigger/scripts/check-components.mjs`):** Automated guard enforcing `< 200` lines per `.jsx` component and zero direct imports from `web/trigger/engine/` into `web/trigger/components/`.

### The 4 Coupling & Modularity Choke Points to Resolve Incrementally

1. **Trigger UI `Felt Kit` god-object & fixture coupling (`web/trigger/shell/`)**
   - `ShellPresenter.mjs`, `projections/layout-tree.mjs`, `projections/frame-model.mjs`, `projections/inspector-history.mjs`, and `library-model.mjs` build a flat ~100-field `model` god-object seeded with hard-coded `"Felt Kit"` fixture assumptions (`k60`, `snareH`, `amen_172.wav`, `Lush`).
   - `parameter-units.mjs` branches on hard-coded display names (`'Lush Tune'`, `'Lush Pan'`, `'Lush Level'`) instead of projecting solely from `ParameterMetadata`.
   - `library-model.mjs` triggers page navigation directly on tree selection, violating `Selection ≠ Navigation`.

2. **`trigger-host` & `native-document.mjs` single-sampler funnel**
   - Although `rust-engine` already supports oscillators, filters, envelopes, LFOs, `envelope_follower`, FX primitives, `poly` regions, and defined modules, `src/trigger-host/src/parameters.rs` currently rejects defined modules and root modules outside `midi_input | sample_map_player | audio_mixer | control_mixer`.
   - `web/trigger/engine/native-document.mjs` compiles only `sample_map_player` documents and explicitly rejects modulation, FX chains, non-default buses, and voice modules.

3. **Closed-enum Rust primitive dispatch & monolithic files**
   - Adding one new primitive currently requires editing 7 separate `match` dispatch sites across `builtins.rs`, `preparation.rs`, `graph_processor/state.rs`, `realtime_graph_processor.rs`, `polyphony.rs`, and `dispatch.rs`.
   - Several core files have grown past maintainable cohesion boundaries: `preparation.rs` (7,156 lines), `ffi.rs` (3,095 lines), `realtime_graph_processor.rs` (3,089 lines), `patch.rs` (2,502 lines), `kernel.rs` (2,447 lines), `trigger-host/runtime.rs` (2,224 lines), and `trigger-host/parameters.rs` (2,084 lines).

4. **Opaque compiled vendor design-system bundle**
   - `web/trigger/vendor/design-system/primitives.mjs` wraps a pre-compiled `_ds_bundle.js` export. It is safe to reuse its CSS tokens and drawing helpers temporarily, provided our `D8` framework defines clean, first-class authored component boundaries so new UIs never depend on an uneditable compiled blob.

---

## 2. Target 4-Layer Composable Architecture

```mermaid
flowchart TB
    L1["Layer 1: Text-First Container & Schema\n(YAML Patches/Presets, assets/, originPath, Trust Gate)"]
    L2["Layer 2: Trait/Registry Rust DSP & Kernel Runtime\n(ModuleDescriptor + ModuleRuntime, Latency & CPU, Hooks)"]
    L3["Layer 3: Generalized Session & Host Authority\n(InstrumentSession, TriggerHost, Trigger & Trigger FX Entrypoints)"]
    UI["Layer 4A: Trigger UI (D8)\nTakes + Context Hooks + ComponentRegistry"]
    MCP["Layer 4B: Local DanDrum MCP Server (D9)\nBYO Agent (Codex / Claude / agy)"]

    L1 --> L2
    L2 --> L3
    L3 --> UI
    L3 --> MCP
```

### Layer 1 — Text-First Container & Schema (`D3`, `D10`, `D12`, `D13`)

- **Structured text first:** Patches, Presets, manifests, non-destructive prep history, modulation/routing, view layout metadata (`metadata.trigger`), defined modules, script modules, `D8` UI modules, and eventual `D5` Level 4 Rust source remain clean, diffable text.
- **Binary only for binary artifacts:** Content-addressed `assets/<sha256>.*` (samples, loops, IRs, captured/frozen audio), optional preview clips (`D4`), and optional compiled sandboxed DSP artifacts (`.wasm`, always paired with canonical Rust source).
- **Schema versioning & resource scaling:** Explicit schema versions with deterministic migrations (`D12`), optional bounded RAM/disk streaming and shared pack deduplication with one-click **"Consolidate all assets"** (`D13`), non-critical `originPath`, and an explicit trust gate before running untrusted container code.

### Layer 2 — Trait/Registry-Based Rust DSP & Kernel Runtime (`D5`, `D11`, `D14`, `D15`, `D17`)

- **Single registration contract per primitive/module:** Consolidate metadata and execution behind focused `ModuleDescriptor` (ports, static args, `ParameterMetadata`, declared latency) and `ModuleRuntime` (prepare, reset, `process_block`, `handle_event`, CPU attribution) traits/registries, eliminating scattered `match` switches.
- **Deterministic CPU baseline & optional GPU seam:** Reproducible seeded variation and sample-rate independence (`D14`), per-module CPU attribution and overload watchdogs (`D15`), and an optional off-callback compute backend for long convolution IRs, spectral work, and offline renders (`D17`).
- **Phase-honest hooks (`D11`):** Block-scheduled deterministic event/script hooks separated cleanly from zero-allocation DSP audio hooks.

### Layer 3 — Generalized Session & Host Authority (`D6`, `D9`, `D11`)

- **One Patch/Session command core:** Generalize `InstrumentSession` + `TriggerHost` to admit any valid kernel Patch (synths, samplers, hybrids, `poly` regions, modulation, FX chains, arbitrary named buses) within bounded safety budgets—replacing the single-sampler funnel.
- **Equal clients for Human UI and MCP (`D9`):** Expose one unified Command, Query, Telemetry, Latency/CPU Attribution, Note-Path Diagnostic (`US-6.1`), and Structured Engine/Fault Log (`US-6.2`–`US-6.3`) boundary shared equally by the Trigger UI and the local session-authenticated DanDrum MCP server.
- **Dual JUCE-free plugin entrypoints (`D6`):** Thin `Trigger` (Instrument) and `Trigger FX` (Audio Effect) adapters over the exact same host, session, and Patch format (`clap-adapter`, `vst3-adapter`).

### Layer 4 — Progressive-Altitude Composable UI Framework (`D1`, `D2`, `D7`, `D8`, `D11`)

- **Narrow props & focused React bindings (no god-object):** Replace the flat 100-field `model` prop bag with focused read/write hooks (`useParameter(id)`, `useEntity(id)`, `useSelection()`, `useTelemetry()`, `useCapabilities()`, `useFaultLog()`).
- **Registry-driven 4-altitude resolution (`D8`):**
  1. *Altitude 1 (Zero UI code):* `MetadataAutoPanel` renders any module automatically from `ParameterMetadata`.
  2. *Altitude 2 (High-level domain widgets):* Density-adaptive widgets (`EnvelopeCard`, `FilterStrip`, `WaveformCanvas`, `VoicePolicyStrip`, `MeterBar`, `BypassHeader`).
  3. *Altitude 3 (Mid-level pre-bound controls):* Atomic controls (`Knob`, `Slider`, `Toggle`, `Segmented`, `Numeric`, `TapPicker`) bound purely by canonical ID.
  4. *Altitude 4 (Custom code when prudent):* Presentation-only custom React components registered in `ComponentRegistry` by module/entity type.
- **Clean authored primitives (no compiled vendor lock-in):** Build Trigger's UI primitives directly in clean, authored React sharing the existing CSS design tokens—retiring dependence on the opaque compiled `_ds_bundle.js` export.

---

## 3. Standing Component-Design Guardrails

1. **Two-track evolution strategy:**
   - **Rust engine & host core (`rust-engine`, `instrument-session`, `trigger-host`, `clap-adapter`, `vst3-adapter`):** Refactor incrementally via strangler-fig (`#55`, `#56`) while keeping all existing tests, allocation-free audio callbacks, and strict coverage green at every commit—never creating a parallel second engine.
   - **Trigger UI (`web/trigger`):** Perform a **clean, structured rebuild starting from a minimal, genuinely audible Simple Sampler** built from day one on authored `D8` primitives (`#57`), narrow context hooks + `ComponentRegistry` (`#54`), and zero `Felt Kit` god-object or `_ds_bundle.js` baggage—so each subsequent capability adds cleanly onto a sound foundation (`Felt Kit` remains purely an optional demo Patch/Preset, never UI shell code).
2. **No god-object prop drilling & zero fixture names in UI/shell:** Never hard-code fixture IDs or display names (`Felt Kit`, `Lush Tune`, `k60`) in shell logic or UI components. Drive labels, units, ranges, domains, timing, and scope purely from `ParameterMetadata` and entity schemas.
3. **Single registration point for new DSP primitives and UI panels:** Do not add new branches to scattered `match` / `switch` chains; register via the module/component registry contracts.
4. **One authoring authority for UI and MCP (`D9`):** Every mutation flows through validated session commands with atomic undo/redo and structured fault logging—no shadow state or UI-only backdoors.
5. **Enforce module cohesion & size ceilings:** Keep React `.jsx` components under 200 lines with zero `engine/` imports (`check-components.mjs`); when modifying >1,000-line Rust monoliths (`preparation.rs`, `realtime_graph_processor.rs`, `parameters.rs`, `runtime.rs`, `ffi.rs`), extract cohesive sub-modules along domain seams rather than adding to the monolith.
6. **Strict realtime phase separation (`D11`):** The audio callback stays allocation-free and lock-free; file I/O, preparation, decoding, analysis, UI projection, and MCP communication remain strictly off-audio.
7. **Use legacy `web/trigger/` as a reference, never copy wholesale:** Original `web/trigger/` already solves many sampler, waveform, and studio UX details and edge cases. Consult it as a behavioral and feature reference when expanding `web/trigger-v2/`, but re-implement capabilities cleanly on the `v3` protocol, narrow context hooks, and authored `D8` primitives—never copying legacy modules wholesale or importing its `Felt Kit` god-object, fixture hard-coding, or `_ds_bundle.js` coupling.
8. **Verify real plugins, not just browser previews:** Any change touching Trigger UI, `v3` IPC, `trigger-host`, or engine surfaces must be verified against the real CLAP (`DandrumTrigger.clap`) and VST3 (`DandrumTrigger.vst3`) plugin binaries (dynamic host suites, `trigger-editor` packaged-asset validation, and native X11/WebKitGTK editor-to-audio end-to-end checks), in addition to browser previews.
9. **Always update ticket progress alongside verified milestones:** Every verified slice or pushed milestone must update the corresponding GitHub issue(s) (and parent epic `#5` when milestone state advances) with commit-bound evidence, verified test results, and remaining criteria—closing tickets only once all acceptance criteria and merge rules are satisfied.
