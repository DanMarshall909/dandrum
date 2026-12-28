## Why

A filter's `cutoff` control runs from 20 Hz to 8 kHz, so a filter at its highest setting still removes the top octave
and more (GitHub #62). Values above 1.0 do open it further, but nothing says so. Plugin filters conventionally reach
20 kHz, and so do the echo's `damping_cutoff` and the cutoff drawn by this repository's own sampler editors.

## What Changes

- **BREAKING** `cutoff` 0..1 maps to 20 Hz..20 kHz, evenly in pitch. It was 20 Hz..8 kHz.
- The default moves from 0.5 to 0.43367666, so an unset filter stays at 400 Hz.
- Checked-in patches are converted to the same frequencies and sound as before, except
  `tb303-acid.yaml` at its highest controls, which was locked in an oscillation at the Nyquist frequency. Fixed values are multiplied by
  ln 400 / ln 1000 = 0.8673533; where a signal drives `cutoff`, a scale of that factor is applied to the signal.
- A Moog filter is fully open from a sixth of the sample rate upwards. It used to amplify there, and with resonance it
  locked into an oscillation at the Nyquist frequency. A Moog filter set above that point, or just below it with
  resonance above about 0.45, sounds different.
- Test-only: the spectral threshold clamp is tested just above 0 dBFS, a review finding on #62.

A patch outside this repository is converted the same way: multiply what reaches `cutoff` by 0.8673533.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `filter-module`: the range and default of `cutoff`; the comb scenarios that quote its frequencies.

## Impact

- `src/rust-engine/src/filter/mod.rs` and the filter's default in `kernel/builtins.rs`.
- `tb303-acid.yaml`, `envelope-filter-modulation.yaml` and `synthetic-808-kick.yaml`, with the reference copies their
  migration tests compare them with; the step sequencer's patch and the
  filter UI spike.
- The render baseline: patches with a filter move at rounding level.
