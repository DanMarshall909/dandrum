## Why

The plain sample rate bends the slope of a high cutoff, and has no room for the harmonics that saturation makes, so they
fold back as tones that are out of tune. Fitted to recordings of a Moog Ladder with its filter wide open, ours comes 2 to
2.6 dB closer at twice the rate, once the short delay of the conversions is allowed for. Darker notes do not change. The
owner asked on 2026-12-30 to continue in this direction.

## What Changes

- `filter` takes a static `oversampling` of 1 or 2 with `algorithm: moog`. The default, 1, changes no sound.
- A tool and a guide for matching our sound to recordings of hardware.

## Capabilities

### Modified Capabilities

- `filter-module`: adds the requirement for oversampling.

## Impact

- `src/rust-engine/src/filter/oversampled.rs`, `examples/match_filter.rs` and `docs/filter-matching.md`, new.
- The engine's `filter` module becomes public, for the tool.
