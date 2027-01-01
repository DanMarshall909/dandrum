# Script Modules

Rhai script modules run once per processing block for event and scalar-control policy: note routing, velocity mapping, probability, and small bits of persistent numeric state. A script's scalar control output fills the per-sample control buffer with the same value for that block; other control sources may change every sample.

## Playing live

A script module plays live, in Patch Player and in a studio, as well as in an offline render. What it does with an event or a control happens in the same block.

- **Notes come from a `midi_input` module.** Connect `midi.events` to the script and the script's output to `voices.notes`. A root `notes` port always plays the `poly` modules directly, so a script behind one gets nothing.
- **Work is limited.** A script may take 10,000 operations for each block. One that goes on is stopped for that block, its outputs are 0 or nothing there, and it runs again in the next block.
- **Memory is limited.** Each script has 1 MiB of its own, reserved when the patch is loaded, and up to 64 scripts can be loaded at once. A script that wants more is stopped until the patch is loaded again.
- **Failures are told.** Patch Player shows what went wrong under the patch's name, and a studio writes it in its log: the module, and the limit if it was one. The rest of the patch plays on.

In a studio, a script can also shape what a knob or a pad does, with `through: { script: shapes/square.rhai }` in a binding. The file has the same `process(ctx)`. It reads a value from 0 to 1 as `ctx.controls.value` and gives another with `ctx.control("value", …)`. If it gives none, the target stays as it is.

```rhai
fn process(ctx) {
  let value = ctx.controls.value;
  ctx.control("value", value * value);
}
```

## Event timing

Each event in `ctx.events` has an `offset`, its frame within the block. Events come in time order. `ctx.emit` places an event at its `offset`, so passing an event on keeps its timing. Change the field to move the event:

```rhai
for event in ctx.events {
  event.offset += 24;
  ctx.emit("late", event);
}
```

An offset outside the block is moved to the block's first or last frame, so a script cannot delay an event into a later block. In a patch with a `poly` module, the engine splits a block at each MIDI note and runs the script once for each part. Offsets then count from the start of that part.

An event created without an `offset` is placed at the start of the block. The offset must be an integer; an event with any other value is discarded.

## Scope

Scripts are not audio DSP modules. They cannot declare audio ports, do not receive audio buffers, and must not implement oscillators, filters, convolution, sample-by-sample processing, or other audio-rate behaviour.

Build reusable or performance-critical DSP as Rust primitives, then connect those primitives with YAML. Use scripts to decide which events and controls feed those primitives.

For audio-derived control signals, prefer `envelope_follower` and `curve_mapper` modules. They convert audio energy into deterministic control buffers inside the Rust render path, so patches can route ducking, filter modulation, and dynamics-style control without scripts receiving audio-rate data.
