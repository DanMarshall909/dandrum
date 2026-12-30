## Why

Dandrum builds CLAP and VST3 instruments but has nothing of its own to play them in. The owner asked for a loop-based
step sequencer that sends MIDI, records keys and knobs, works like a groovebox, and hosts plugins, so that it doubles as
a simple DAW for using Dandrum's own plugins every day.

## What Changes

- A standalone app, `Dandrum Groovebox` (`./demo groovebox`): 8 tracks, 16 patterns, up to 64 steps per track.
- It records keys and knobs from MIDI or the panel, live over the loop or step by step, and sends MIDI on each track.
- Each track has a chain of plugins, CLAP or VST3: an instrument followed by effects.
- Projects are YAML files made to be read and edited by hand.

## Capabilities

### New Capabilities

- `groovebox`: the sequencer, recording, plugin chains, project files and panel.

### Modified Capabilities

None. `add-plugin-host-module` is a different feature: it puts a plugin inside a patch, and stays parked.

## Impact

- New: `src/groovebox-core/` (Rust crate), `src/groovebox/` (JUCE app), `cmake/GrooveboxTargets.cmake`, tests, demo entry.
- `dandrum-stepseq`, the older terminal sequencer, is unchanged.
- No change to the engine or to existing plugins.
