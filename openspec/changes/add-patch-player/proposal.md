## Why

Trying a patch in a DAW meant building a plugin around it. The owner asked for a testing plugin where controls can be
bound to inputs and outputs, audio and MIDI come from the host, and the synth or effect is only YAML.

## What Changes

- Two plugins from one processor: `Dandrum Patch Player` (instrument) and `Dandrum Patch Player FX` (effect).
- They open any patch, reload it on save, and bind its ports to knobs, MIDI and host audio buses.
- New C functions, `dandrum_patch_*`, open a patch, list its ports and prepare it with every audio and control port as a
  host bus. Errors name the modules that cannot play live.
- The shared file watcher also compares content, so a second save within the same second is noticed.

## Decisions

- 32 fixed knobs whose names follow the patch. Hosts do not accept a changing parameter count, and an automation lane
  must keep pointing at the same parameter.
- **Deviation from convention:** sustain pedal (CC 64) does not hold notes; it is only a bindable controller. The engine
  has no pedal handling, and the plugin adds no behaviour that is not in the patch.
- Incoming MIDI is not passed through; only bound control outputs send MIDI.
- Not included: note output, since the engine has no event outputs, and live script modules, which allocate.

## Capabilities

### New Capabilities

- `patch-player`: the plugins, their bindings, reloading and saved state.

## Impact

- New: `src/patch-player/`, `src/rust-engine/src/ffi/patch_handle.rs`, `cmake/PatchPlayerTargets.cmake`.
- Changed: `ffi.rs`, `realtime_graph_processor.rs` and `InstrumentFileWatcher`.
