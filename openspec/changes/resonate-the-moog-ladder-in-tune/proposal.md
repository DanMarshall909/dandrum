## Why

The Moog filter could not self-oscillate, which its spec requires, and its resonance faded as the cutoff rose (#62). Its
feedback was one sample late, so it had to be held back to stay stable. The owner asked on 2026-12-29 for a filter that
solves the feedback within the sample, if it sounds better.

## What Changes

- **Changes sound**: every patch with a Moog filter. Resonance has the same strength at every cutoff: at 0.9 the level
  at the cutoff is 13 dB, where it was 5 dB at 400 Hz and -4 dB at 2 kHz.
- From a `resonance` of about 0.95 the filter plays its own cutoff frequency, in tune, once a sound has started it.
- Resonance takes more from the low frequencies when the filter is open: 11 dB at 0.65 and 20 kHz, where it was 6 dB.
  The analogue ladder does the same. Compensation is possible and is not included.
- With `cutoff` at 1 the filter is a four-pole low-pass at 20 kHz, no longer level: 0.7 dB down at 10 kHz and 8 dB at
  19 kHz, at 48 kHz. The scenario "A fully open Moog filter passes its input" is removed.
- Only the input of the ladder saturates, where every stage did.
- `resonance` 1 now means full resonance; it was scaled by 0.99.
- Near full resonance with the cutoff driven past the top, the filter holds a tone at 0.49 of the sample rate, with a
  peak of 0.11. That is above hearing at 44.1 kHz and up, but 10.8 kHz at 22.05 kHz.
- A cutoff that jumps up in one step can overshoot for a moment: at worst a full-scale square peaked at 1.98 from 0.91 at
  48 kHz. The overshoot lies near half the sample rate, so it should not be heard there, but it can clip. A glide of 5 ms
  leaves about 1.1. A cutoff that falls does not burst.
- Levels change, so match them when comparing. In the render baseline `synthetic-808-kick` peaks at 1.41, from 1.20, and
  `envelope-filter-modulation` at 0.73, from 0.40. `tb303-acid` with every control at its highest peaks at 0.20, from
  0.43.

## Capabilities

### Modified Capabilities

- `filter-module`: "Moog ladder filter produces resonant 4-pole low-pass" describes the new filter.

## Impact

- `src/rust-engine/src/filter/moog.rs`. In a loop on the development machine a sample took about 105 ns, from 88 ns.
- The render baseline changes for `tb303-acid`, `synthetic-808-kick` and `envelope-filter-modulation`.
