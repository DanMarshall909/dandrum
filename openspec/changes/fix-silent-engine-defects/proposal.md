## Why

GitHub #62 lists suspected engine defects, weak tests and wrong spec values. Tests confirmed the defects below. None is
reached by a checked-in patch, so no existing render changes; the ones that do change a sound are held separately.

## What Changes

- A connected `dynamics-processor` sidechain is used even when it carries 0.0. Before, a silent sample fell back to the
  audio input and compressed it.
- `spectral_processor.mix` delays the dry signal by the module's latency. Before, a partial mix was a comb filter.
- **BREAKING** `spectral_processor.fft_size` must be even. Odd sizes loaded but did not resynthesise. Zero and negative
  sizes were already refused.
- A NaN or infinity no longer stays in a filter's state until reset.
- **BREAKING** An empty `module_definitions` entry named like a built-in is rejected. It was taken for that built-in, and
  for `sample_map_player` it stopped the engine with a panic.
- Delay line: a read at the maximum delay returned the newest sample when that maximum was a power of two, and cubic
  reads next to the newest sample included the oldest.
- Specs: Linkwitz-Riley bands are at -6 dB at the crossover, not -3 dB; the cubic midpoint of 0, 0, 1, 0 is 0.5625; a
  delay is clamped to 0, not 1.
- Tests that could not fail are replaced: Moog slope, delay reset, the C function inventory and the clamp of the spectral
  threshold. Convolution reset is held to exact silence.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `built-in-modules`, `filter-module`, `spectral-processing`, `delay-line`, `frequency-splitter`, `fft-analysis`,
  `module-authoring`, `modulation-semantics` (a scenario title only).

## Impact

- `src/rust-engine/src/`: `graph_processor/`, `spectral.rs`, `compiled_patch.rs`, `delay_line.rs`, `kernel/document.rs`.
- `spikes/filter-ui/shared/`: one definition of the cutoff curve.
