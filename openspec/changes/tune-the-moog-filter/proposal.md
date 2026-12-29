## Why

The owner asked on 2026-12-29 for filter tuning in the DSP engine that is general: a patch should say which type of
adjustment it wants, where it acts and how much, including non-linear ones. YAML can already shape a sound before and
after a filter, but it cannot reach inside the loop that makes the filter resonate.

## What Changes

- `filter` takes a static list, `adjustments`. Each entry has a `name`, a `type`, usually a place `at`, and its settings.
- First types: `saturate` (shape, amount, bias), `low_cut`, `high_cut` and `bass_compensation`.
- Places: `input`, `feedback`, `stages` (saturation only) and `output`.
- Each entry adds a control input with its name, so a knob, MIDI or a cable can move it.
- A filter without the list is unchanged, to the sample. No existing patch changes.
- The Patch Player starters gain `bass` and `dirt` knobs, after the existing ones, at 0.

## Capabilities

### Modified Capabilities

- `filter-module`: adds the requirements for adjustments.

## Impact

- `src/rust-engine/src/filter/adjustment.rs` and `filter/moog/adjusted.rs`, new.
- The kernel resolves the added inputs from the static list, as it resolves channel counts.
- `schema/patch.schema.yaml` and `src/patch-player/starters/`.
