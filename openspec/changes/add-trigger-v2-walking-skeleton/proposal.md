# Change: Trigger v2 Simple Sampler Walking Skeleton

## Why

Establish the clean, composable walking skeleton for Trigger's structured UI rebuild (`#54`, `#57`) on top of real Rust engine audio, lock-free metering, real latency attribution (`US-4.4`), and a clean `v3` named-JSON host protocol (`protocol_v3.rs`), leaving legacy `web/trigger/` and `v1`/`v2` protocol consumers intact side-by-side until parity is reached.

## Links

- Epic: `#5`
- Related issues: `#7`, `#54`, `#57`
- Vision & architecture: `docs/trigger/product-ux-vision.md`, `docs/trigger/component-architecture.md`

## What Changes

1. **Rust Engine (`src/rust-engine`)**:
   - Extend `LatencyPlan` (`kernel/latency.rs`) to record per-node arrival/output latencies and critical-path membership.
   - Add `PreparedKernelInstrument::latency_report()` (`preparation.rs`) exposing serializable contributors (`own_samples`, `accumulated_samples`, `on_critical_path`, `region_path`) and compiler compensation summaries.
2. **Trigger Host (`src/trigger-host`)**:
   - Add lock-free stereo output peak metering (`Arc<[AtomicU64; 2]>`) in `runtime.rs` with `RuntimeControl::take_output_peaks_db()`.
   - Add `protocol_v3.rs` implementing a clean named-JSON `v3` protocol (`session.get`, `session.applyPatch`, `session.undo`, `session.redo`, `session.jobStatus`, `parameter.*`, `note.*`, `audio.getWaveform`, `telemetry.get`, `files.*`) with structured fault objects and unfrozen sampler parameter surfaces, while preserving `v1`/`v2`.
   - Project bounded `document.latency` in `SamplerProjection` with worst-case wire reservation in `ProjectedActivation`.
3. **Trigger v2 Clean UI (`web/trigger-v2/`)**:
   - Build a minimal, genuinely audible Simple Sampler walking skeleton with pure authored `D8` UI primitives reusing CSS design tokens (zero `_ds_bundle.js`, zero `Felt Kit`), narrow React context hooks (`useParameter`, `usePatch`, `useTelemetry`, `useFaultLog`), and `ComponentRegistry` (Altitude 1 `MetadataAutoPanel` + Altitude 2 `SimpleSamplerPanel` + Altitude 3 `BoundKnob`).
   - Support dual transports (`V3NativeClient` and browser `PreviewClient`), real waveform + Start/End + Loop editing, always-playable Playbar + QWERTY toggle, live Latency Attribution popover, and filterable Activity/Fault Log drawer.
   - Register `trigger-v2` in `scripts/demos.json` and `README.md`.
