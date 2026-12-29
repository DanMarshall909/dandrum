## Why

A biquad whose cutoff jumps can overflow (GitHub #62). It stores its past outputs, and those hold too much energy for
the new settings after a jump. Full-scale noise with a square wave on the cutoff reached infinity within a second.

## What Changes

- The biquad is computed as a state-variable filter with trapezoidal integration. Static settings sound the same.
- A patch that modulates the cutoff of a biquad no longer overflows. One that modulates the resonance
  of a high-pass or peaking filter hears less boost, less resonance or a shallower cut than before, from a few
  decibels for a slow sweep to about 20 dB at audio rate (design decision 4). A low-pass keeps its level.
- No checked-in patch renders differently: the render baseline matches to the bit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `filter-module`: a biquad stays bounded while its settings change.

## Impact

- `src/rust-engine/src/filter/biquad.rs`, which the frequency splitter also uses.
