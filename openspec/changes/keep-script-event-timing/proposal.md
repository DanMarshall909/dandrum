## Why

A script module runs once per block. It receives its events without their position in the block, and every event it
emits is placed at frame 0 (GitHub #62). In a patch without a `poly` module, a note routed through a script plays up to
one block early, and its timing depends on the block size. With one, the engine already splits blocks at each note, so a
routed note is on time, but a script cannot place an event anywhere else. Built-in event modules, and MIDI in
every plugin format, keep the position.

## What Changes

- Each event a script reads has an `offset`: its frame within the block. Events are in time order across input ports.
- An emitted event is placed at its `offset`, so `ctx.emit("kick", event)` keeps the timing. An offset outside the
  block is moved to the block's first or last frame. An event without one is placed at frame 0, as before.
- A `poly` module applies each note at its frame when notes arrive in the middle of a block.
- **BREAKING** A patch without `poly` that passes events through a script now plays them at their own frame, not at the
  block's start.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `script-modules`: the timing of events that scripts read and emit.

## Impact

- `src/rust-engine/src/script.rs`, the script step in `graph_processor/`, and `docs/script-modules.md`.
- Offline rendering only: the realtime path does not run scripts.
