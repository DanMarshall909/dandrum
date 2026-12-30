## Why

Four gaps kept the playable TB-303 from the hardware: a fitted curve for the accent's loudness, one low cut standing in for
the capacitors around the filter, knobs on their own scales, and no trace of an aging machine. The owner asked for all four
on 2026-12-30, the last one adjustable.

## What Changes

- `algorithm: diode_ladder` cuts the lows of its feedback, and its gain follows the circuit. Only `tb303.yaml` uses it.
- The accent's loudness comes through a threshold, as through the original's diode.
- **BREAKING for `tb303.yaml`:** `cutoff`, `resonance`, `env_mod`, `decay` and `accent` run from 0 to 1 as the hardware's
  knobs do. `decay` replaces `decay_ms`. Settings saved with the old scales sound different.
- New primitive `drift`, and the controls `drift`, `noise`, `variation` and `unit`, all without effect at their defaults.
- **`tb303.yaml` sounds different.** No other patch changes.

## Capabilities

### Modified Capabilities

- `filter-module`: the diode ladder's feedback and gain.
- `built-in-modules`: `drift`.
- `acceptance-examples`: the playable TB-303's knobs, accent and imperfections.

## Impact

- `src/rust-engine/src/filter/diode_ladder.rs`, `src/rust-engine/src/drift.rs` (new), `examples/patches/tb303.yaml`.
