## Why

Two built-in DSP modules do not behave as a plugin developer expects (GitHub #62, found while fixing #61):

- The comb filter's `cutoff` runs backwards: raising it lengthens the delay and lowers the pitch. Its delay is also one sample short, and changing it mid-note misplaces the samples it holds.
- Convolution only ever plays the first 512 output samples of each block, so an impulse response longer than 512 taps is cut off and every block loses its tail. Its internal dry signal is not delayed to match the wet signal.

## What Changes

- **BREAKING** Comb `cutoff` uses the same control-to-frequency curve as the other filter algorithms (20 Hz to 8 kHz) and sets the comb's fundamental: delay = sample rate ÷ frequency. Raising cutoff raises pitch. No checked-in patch uses the comb algorithm.
- The comb delay is exactly the requested number of samples, and changing it mid-note keeps the held samples in order.
- Convolution renders the whole impulse response with a frequency-domain delay line and one inverse transform per block.
- **BREAKING** Convolution delays its dry signal by its declared latency (512 samples), so its wet/dry mix is time-aligned and its output always arrives at the declared latency, including with no impulse response.

## Capabilities

### New Capabilities

- `convolution-module`: what the convolution module renders — full impulse response, latency, wet/dry alignment, reset and realtime safety.

### Modified Capabilities

- `filter-module`: adds how the comb algorithm reads `cutoff` and how its delay line behaves when the delay changes.

## Impact

- `src/rust-engine/src/filter/comb.rs`, `filter/mod.rs`, `convolution.rs` and their tests; `graph_processor/realtime_allocation_tests.rs`; latency tests.
- Memory: convolution keeps one spectrum history per partition per channel (about 8 KiB per 512 taps), allocated at preparation.
- Not in scope: spreading convolution work across callbacks; non-uniform partitioning; other #62 findings.
