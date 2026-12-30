## Why

The playable TB-303 played one fixed square, matched at a low C, and treated each accent alone. On the original the square
changes with the pitch, resonance shapes the accent, and close accents climb. The owner asked for the accents, and for the
real instrument's square and saw, on 2026-12-30.

## What Changes

- `oscillator` gains the waveforms `clean_saw` and `transistor_square`.
- New primitive `accent_sweep`.
- `tb303.yaml` uses all three, and `accent` starts at 0.8. **It sounds different.** No other patch changes.

## Capabilities

### Modified Capabilities

- `built-in-modules`: the two waveforms and `accent_sweep`.
- `acceptance-examples`: the playable TB-303 follows both circuits.

## Impact

- `src/rust-engine/src/oscillator/circuit.rs` and `src/rust-engine/src/accent_sweep.rs`, new.
