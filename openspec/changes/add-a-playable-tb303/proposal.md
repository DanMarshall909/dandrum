## Why

The owner asked on 2026-12-30 for the full TB-303 as an instrument that plays in a DAW through Dandrum Patch Player, with
accents from velocity. The diode ladder (`add-the-diode-ladder`) supplies its filter; `tb303-acid.yaml` was never fitted
to a real one.

## What Changes

- A new patch, `examples/patches/tb303.yaml`. No engine code and no existing patch changes.

## Capabilities

### Modified Capabilities

- `acceptance-examples`: adds the playable TB-303.

## Impact

- The patch, its tests, `docs/tb303.md`, and the README.
