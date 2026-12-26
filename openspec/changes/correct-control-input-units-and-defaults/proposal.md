## Why

Four built-in control inputs do not behave as their declarations, or a plugin developer, would expect
(GitHub #62):

- A non-finite value on a ranged input is delivered unchanged, so `+Inf` cabled into `gain.gain` reaches the audio
  output.
- `spectral_processor.threshold` declares −100..0 dB with a default of −40 dB, but the DSP reads `value × 80 − 40`, so
  the default gate threshold is −3240 dB and never gates.
- The `adsr` time inputs are read as milliseconds above 1 and as a normalised position otherwise, over ranges narrower
  than those declared (`decay` stops at 1000 ms although 5000 ms is declared).
- An uncabled `saturator.bias` reads 0, which the DSP maps to a DC offset of −1.

## What Changes

- A non-finite value on a ranged control input reads as the input's declared default.
- **BREAKING** `spectral_processor.threshold` is a level in decibels, as declared, and is clamped to its range. A patch
  that cabled a 0..1 value must send decibels. The default gate now gates at −40 dB.
- **BREAKING** `adsr` `attack`, `decay` and `release` are milliseconds over their whole declared range and declare the
  `ms` unit. A value in 0..1 is no longer a normalised position, `attack: 0` is an immediate attack instead of 2 ms,
  and values above the old internal limits (100, 1000 and 3000 ms) now take effect.
- `saturator` declares `drive`, `bias` and `curve_select` as normalised 0..1 inputs; `bias` defaults to 0.5, which is
  no offset. Cabled values keep their meaning.
- Both exemption lists (inputs without a unit, inputs not clamped) are removed.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `modulation-semantics`: non-finite values read as the default; no unit or clamp exemptions remain.
- `spectral-processing`: the gate threshold is a control input in decibels.
- `built-in-modules`: `adsr` times are milliseconds; `saturator` control inputs have neutral defaults.

## Impact

- `src/rust-engine/src/graph_processor/` (ADSR, spectral and saturator render paths, input clamp),
  `kernel/builtins.rs`, `preparation/lowering.rs`, `compiled_patch.rs`.
- Render baselines of patches that use `adsr` with `attack: 0` or times beyond the old limits.
- No C interface change.
