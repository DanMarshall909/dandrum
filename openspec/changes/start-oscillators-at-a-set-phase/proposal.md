## Why

An oscillator in a reused voice started wherever its last note left it, so two equal drum hits had different attacks
(#62). The owner decided on 2026-12-29 that a note starts at phase 0, with a parameter to change it.

## What Changes

- **Changes sound**: an `oscillator` in a `poly` voice starts each note at its new `phase` input, 0 to 1 of a cycle and 0 by default. It is
  read when the note starts, so moving it during a note does nothing. The LFO already restarted with each note.
- The new static parameter `phase_mode` is `retrigger` by default. `free` keeps the previous behaviour.
- An oscillator outside a `poly` gets no note and still runs free, so `tb303-acid`, `synthetic-snare`, `minimal-tune`,
  `minimal-event-osc-vca` and `event-routing-drum-machine` do not change. It reads `phase` only at the start and after an
  engine reset.
- Two oscillators in one voice now start aligned on every note, not only on the voice's first. Detuned layers lose their
  variation from note to note; `free` restores it.
- A note that steals a sounding voice now also restarts the waveform, which can click where the old note was loud.
- In the render baseline, `drum-808-cowbell` with every control at its minimum and `modulation-base-and-depth` change.
  Other patches with an oscillator in a `poly` voice change from the second note a voice plays.

## Capabilities

### Modified Capabilities

- `state-reset`: "Voice-scoped module state SHALL be reset on note retrigger" states where an oscillator starts.

## Impact

- `src/rust-engine/src/graph_processor/modules/oscillator.rs`, `kernel/builtins.rs`, `compiled_patch.rs`.
