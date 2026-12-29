## Why

`note_to_control` sets frequency, pitch ratio and velocity to 0 at a note-off. A patch that scales its output by
velocity goes silent at once, whatever release its envelope has, and one that tunes an oscillator by pitch ratio drops to 0 Hz.
Synthesisers keep both through the release (#62).

## What Changes

- The three outputs keep the last note's values after its note-off. Slide still returns to 0.
- **Changes sound**: `tb303-acid`, the `module-impulse-*` examples and `module-velocity-vca` now play the release that
  was cut off. In the 808 conga and tom, the 909 kick, snare and tom, and `synthetic-808-kick`, the oscillator no
  longer stops at a note-off, which left an inaudible constant offset. It finishes at its pitch. The conga's only voice
  is busy about 21 ms longer, so of sixteenth notes at 120 BPM it plays 4 in 16 instead of 5.
- A patch that has no envelope and only scales by velocity no longer stops at a note-off: a mono one plays on, and a
  poly voice plays until the release timeout of 5 seconds. No checked-in patch does this.

## Capabilities

### Modified Capabilities

- `built-in-modules`: "Note-to-control module" states what follows a note-off.

## Impact

- `src/rust-engine/src/graph_processor/arena_processing.rs`, and the reference renderer in `processing.rs`.
