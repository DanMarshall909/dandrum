# Script Modules

Rhai script modules run once per processing block for event and scalar-control policy: note routing, velocity mapping, probability, and small bits of persistent numeric state. A script's scalar control output fills the per-sample control buffer with the same value for that block; other control sources may change every sample.

## Event timing

Each event in `ctx.events` has an `offset`, its frame within the block. Events come in time order. `ctx.emit` places an event at its `offset`, so passing an event on keeps its timing. Change the field to move the event:

```rhai
for event in ctx.events {
  event.offset += 24;
  ctx.emit("late", event);
}
```

An offset outside the block is moved to the block's first or last frame, so a script cannot delay an event into a later block. In a patch with a `poly` module, the engine splits a block at each note it receives and runs the script once for each part. Offsets then count from the start of that part.

An event created without an `offset` is placed at the start of the block. The offset must be an integer; an event with any other value is discarded.

## Scope

Scripts are not audio DSP modules. They cannot declare audio ports, do not receive audio buffers, and must not implement oscillators, filters, convolution, sample-by-sample processing, or other audio-rate behaviour.

Build reusable or performance-critical DSP as Rust primitives, then connect those primitives with YAML. Use scripts to decide which events and controls feed those primitives.

For audio-derived control signals, prefer `envelope_follower` and `curve_mapper` modules. They convert audio energy into deterministic control buffers inside the Rust render path, so patches can route ducking, filter modulation, and dynamics-style control without scripts receiving audio-rate data.
