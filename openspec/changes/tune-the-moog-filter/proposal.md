## Why

The owner asked on 2026-12-29 for filter tuning in the DSP engine, so that a certain sound is easy to reach. The new Moog
ladder loses bass as resonance rises, up to 14 dB, and nothing sets how hard a sound hits its saturation. A patch cannot
build bass compensation from other modules without knowing the ladder's feedback.

## What Changes

- `filter` gains two Control inputs, so a knob, MIDI or a cable can move them while it plays:
  - `bass_compensation`, 0 to 1: the share of the lost bass that is given back.
  - `drive`, 0 to 1: up to 24 dB more input before the ladder saturates.
- Both default to 0, which is the present sound. No existing patch changes.
- Both raise the level at the cutoff too, so a resonant sound gets louder. Neither makes the level up again.
- The biquad and the comb ignore both, as the Moog filter ignores `gain`.
- The Patch Player starters gain `bass` and `drive` knobs, after the existing ones.

The curve of a knob needs no new control: a `curve_mapper` before `cutoff` or `resonance` shapes it.

## Capabilities

### Modified Capabilities

- `filter-module`: adds "The Moog filter has tuning controls".

## Impact

- `src/rust-engine/src/filter/moog.rs`, the `filter` definition and its executor.
- `src/patch-player/starters/`.
