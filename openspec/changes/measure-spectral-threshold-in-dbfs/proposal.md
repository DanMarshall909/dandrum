## Why

`spectral_processor.threshold` is described as dBFS, but the gate compares it with the raw transform magnitude (GitHub
#62). That magnitude grows with the frame size: at the default 2048 frames a full-scale sine reads +54 dB, so the
highest threshold, 0 dB, silences only what lies below about -54 dBFS, and the same setting means something else at
another frame size. A plugin developer expects a gate threshold in dBFS.

## What Changes

- **BREAKING** The gate compares each bin's level relative to full scale: a full-scale sine centred on a bin reads
  0 dB, and so does a constant 1.0, at every even frame size.
- The default of -40 dB now silences bins below -40 dBFS. It used to act at about -94 dBFS at the default frame size.
- Test-only: the unit test of the gate, which passed without a gate, is replaced by tests of its level.

No checked-in patch uses `spectral_processor`, so no render baseline changes. A patch outside the repository keeps its
old behaviour at 2048 frames by lowering its threshold by 54 dB (60 dB for the 0 Hz and Nyquist bins), as far as the
range of -100 to 0 allows.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spectral-processing`: the gate threshold is a level relative to full scale.

## Impact

- `src/rust-engine/src/spectral.rs` and the spectral threshold tests.
- `openspec/specs/spectral-processing/spec.md`, `spec-tests.map`.
