## Why

Logic outside the audio thread (a script, a page, an agent's test) can only start a note *now*, so its timing
depends on how busy it is. The only sequencer is compiled into the groovebox, which is frozen. The studio host
(`add-studio-host`, which builds on this change) needs a small piece of Rust that takes what should happen ahead of
time and makes each thing happen on its exact frame. This change is that piece alone, so it can be built, reviewed
and measured without a host around it.

## What Changes

- A **note scheduler** crate in Rust: a transport in beats; notes, control changes and control ramps, each with a
  track and the beat it happens on; exact frames whatever the block size; late and refused events counted; events
  taken back from a beat onwards; a half-second fall in level on Stop.
- The scheduler knows nothing of patterns, patches or files. It is given events and a number of frames, and gives
  back, for each track, what happens on which frame of the block.
- **Patch Player sets a control at a frame.** Today a control is read once a block from a knob. A control named by
  the patch can now be set from a given frame of a block, gliding as a knob does, and ramped over a length of time.

## Capabilities

### New Capabilities

- `note-scheduler`: the transport, scheduled notes, control changes and ramps on tracks, taking events back, late and
  refused events, and Stop.

### Modified Capabilities

- `patch-player`: a control input can be set by name from a frame inside a block, and ramped.

## Impact

- New crate `src/note-scheduler/` with a C interface, built by CMake as the other crates are.
- `src/patch-player/LivePatch.*` and `PatchPlayerProcessor.*`: a list of control events for the block, applied in
  `fillControl`. Knobs, MIDI bindings and the plugins' behaviour in a DAW are unchanged.
- No app, page or demo changes. Nothing a musician sees changes until `add-studio-host`.
- Plugins in a DAW keep following the DAW's transport, by convention. The scheduler's own transport is for an app.
