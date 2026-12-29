## Why

The poly node counted the silence after a release per block: one loud frame made its whole block count as loud. When a
voice became free therefore depended on where blocks ended, and an event the voices never received could change which
notes played (#62).

## What Changes

- The silence and the release timeout are counted frame by frame.
- A voice adds nothing to the output after the frame it retires at.
- **Changes sound**: a voice can be free earlier, so a note that was refused may play, or may take another voice. A
  voice that retires in an earlier block also stops its oscillators earlier, so its next note starts at another phase.
  That is what changes the 808 cowbell with every control at its minimum: its second hit starts with the opposite sign.
- Not covered: an oscillator keeps running to the end of the block its voice retires in, so the phase a reused voice
  starts at still depends on blocks. That is an open owner decision in #62. `quietest-steal` compares the voices' levels
  in the last rendered part, so its choice also still depends on blocks.

## Capabilities

### Modified Capabilities

- `poly-combinator`: "Voice completion detection" counts silence in frames.

## Impact

- `src/rust-engine/src/graph_processor/polyphony.rs`.
