## Why

The owner asked on 2026-12-30 for the full TB-303 as an instrument that plays in a DAW through Dandrum Patch Player, with
accents from velocity. The diode ladder (`add-the-diode-ladder`) supplies its filter; `tb303-acid.yaml` was never fitted
to a real one.

## What Changes

- A new patch, `examples/patches/tb303.yaml`.
- `decay` carries on from its level when its time changes. It used to jump to where the new time would have put it, so
  sliding into an accent shut the filter and turning the knob up revived a faded note. No existing patch changes its
  recorded sound.

## Capabilities

### Modified Capabilities

- `acceptance-examples`: adds the playable TB-303.
- `built-in-modules`: `decay` carries on when its time changes.

## Impact

- `src/rust-engine/src/decay.rs`, the patch, its tests, `docs/tb303.md`, and the README.
