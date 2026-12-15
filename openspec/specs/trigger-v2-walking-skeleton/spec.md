## Purpose

Specify the clean Trigger v2 walking skeleton (`web/trigger-v2/`), its metadata-driven `ComponentRegistry`, authored `D8` UI primitives, and the `v3` named-JSON host IPC protocol with waveform, metering, latency attribution, and structured fault reporting.

## Requirements

### Requirement: Host exposes named-JSON v3 editor protocol with waveforms, metering, latency, and structured faults

The Trigger host SHALL support a `v3` named-JSON protocol alongside existing `v1`/`v2` framing, exposing `session.get`, `session.applyPatch`, `session.undo`, `session.redo`, `session.jobStatus`, `parameter.*`, `note.*`, `audio.getWaveform`, `telemetry.get`, and `files.*`, returning structured fault payloads on invalid patches or requests without disrupting accepted audio.

#### Scenario: Host v3 protocol serves session latency, waveforms, meters, parameter edits, and structured faults

- **WHEN** an attached v3 client queries `session.get`, `audio.getWaveform`, and `telemetry.get`, applies valid parameter/patch edits, and submits an invalid patch YAML
- **THEN** `v3` SHALL return named JSON results with bounded `latency` attribution, real waveform buckets, live stereo peak dBFS meters, undoable patch updates, and a structured `error` object for the invalid patch while preserving accepted playback and existing `v1`/`v2` compatibility

### Requirement: Trigger v2 walking skeleton builds on authored D8 primitives and metadata-driven registry

Trigger v2 SHALL render in `web/trigger-v2/` using authored React primitives sharing CSS design tokens (without `_ds_bundle.js` or hard-coded fixture names), narrow context hooks, and `ComponentRegistry` supporting `MetadataAutoPanel` fallback alongside the Simple Sampler panel.

#### Scenario: ComponentRegistry resolves Simple Sampler and Altitude 1 MetadataAutoPanel without fixture coupling

- **WHEN** Trigger v2 mounts a sampler patch or an unknown module type declaring `ParameterMetadata`
- **THEN** `ComponentRegistry` SHALL resolve `SimpleSamplerPanel` for the sampler, fall back to `MetadataAutoPanel` for the unknown module using pure `ParameterMetadata` units/ranges/timing, and pass `check-components.mjs` with zero `_ds_bundle` or `Felt Kit` references

### Requirement: Simple Sampler walking skeleton supports end-to-end sample editing, playbar, latency inspection, and fault logging

Trigger v2 SHALL let a musician load/drop a WAV, edit Start/End/Loop and metadata-bound Gain/Pan/Pitch controls with undo/redo, inspect live latency attribution, audition via Playbar/QWERTY toggle, and inspect structured faults on unsupported files without disrupting playback.

#### Scenario: Simple Sampler walking skeleton edits parameters, inspects latency, plays notes, and logs invalid file faults

- **WHEN** a user opens Trigger v2, adjusts a parameter knob with keyboard/pointer, undoes and redoes, opens the latency popover, auditions notes via Playbar/QWERTY, and drops an unsupported file
- **THEN** the control values and waveform update cleanly, undo/redo restores values, the latency popover lists contributor details, notes trigger audio actions, and the Fault Log drawer records the structured fault without breaking the active sampler
