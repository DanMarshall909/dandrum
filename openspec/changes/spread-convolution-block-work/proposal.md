## Why

The convolution does all the work of a 512-sample block on the callback that completes it (GitHub #62). With buffers
smaller than 512 samples, one callback in every few carries the whole load. Measured on the shipped code (release
profile, stereo, 48 kHz, Ryzen 9 5900X), the 99th-percentile block-completing callback used this share of its deadline:

| Impulse response | Average | 32-sample buffer | 64 | 128 |
|---|---|---|---|---|
| 2 s | 1.5% | 25% | 13% | 6% |
| 5 s | 4% | 70% | 35% | 16% |
| 10 s | 10% | 203% | 106% | 68% |

A plugin developer expects a convolution's load to be steady: a 10 s response that averages 10% must not drop out.

## What Changes

- The products of older input blocks with their partitions are summed evenly while the next block is gathered. Only
  the newest block's product and the two transforms remain on the completing sample.
- Latency, output and memory allocation are unchanged, apart from floating-point rounding: the newest product is now
  added last instead of first.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `convolution-module`: adds a requirement that work is spread across the block.

## Impact

- `src/rust-engine/src/convolution.rs` and its tests.
- `openspec/specs/convolution-module/spec.md`, `spec-tests.map`.
- Render baselines of patches with a response longer than one partition may move at rounding level.
