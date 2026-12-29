## Why

The filter's `cutoff` declared no range, so modulation could push it on to a limit that depends on the algorithm and the
sample rate, and tools could not show the range. Synthesisers stop modulation at a fixed end (#62).

## What Changes

- `cutoff` declares the range 0 to 1.2 and is clamped to it like every ranged input. 0 is 20 Hz, 1 is 20 kHz and 1.2 is
  about 80 kHz.
- The end is above 1.0 because `tb303-acid` drives its cutoff past 1.0 when its knobs are turned up. Its Moog filter is
  fully open only from a sixth of the sample rate, 64 kHz at 384 kHz, so a lower end made it quieter at high rates: 1 to
  4 dB at 192 kHz with an end of 1.0. The owner chose 1.2 on 2026-12-29 for that reason.
- **Changes sound** only where a patch goes beyond the range: below 0, or above 1.2 at a sample rate high enough for the
  filter to follow, which is above about 162 kHz for a biquad, 80 kHz for a comb and 478 kHz for a Moog. No checked-in
  patch changes at up to 384 kHz.
- An override of `cutoff` outside the range is refused, and a default outside it reads as the nearest end.

## Capabilities

### Modified Capabilities

- `filter-module`: "Filter has algorithm-adaptive control ports" states the range of `cutoff`.

## Impact

- `src/rust-engine/src/kernel/builtins.rs`.
