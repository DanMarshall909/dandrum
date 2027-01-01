## Why

The owner's direction (2027-01-01, `docs/vision.md`): Dandrum is a workshop. It is a host and an API for building
your own studio, in a format an AI agent can add to, and a musician should build a sequencer and its screens by
prompting, in TypeScript, without ever recompiling Dandrum. Today the only sequencer is compiled into the groovebox
(now frozen), and a scaffolded product must be built before it runs.

This change builds on `add-note-scheduler`, which must be finished first.

## What Changes

- A **studio** is a folder in the musician's own space: `studio.yaml`, patches, one script, pages and data files. It
  is a git repository and carries its own guide for agents.
- A prebuilt **studio host** opens a studio folder. It owns audio, MIDI and timing, plays each track's patch, shows
  each page as a window, and applies a saved patch, script, page or `studio.yaml` while the music plays. Nothing in a
  studio is compiled by the musician.
- **Three tiers of timing.** Keys, pads and bound controllers are realtime, in Rust and C++ only. What the script
  schedules is in time through a short look-ahead. What a page sends is best effort.
- **Realtime bindings, built from parts**: `studio.yaml` wires a source (knob, pad, key) through shaping to a target
  (a track's control, level or mute, a note, the transport, a value the script reads), at once or on the next beat
  or bar. New behaviour is usually new wiring, not new Rust.
- **Engine scripts** (the Rhai script modules the engine already has) are the realtime way to write logic: in a
  track's patch or as the shaping of a binding, run on the audio path, reloaded on save. They now play live.
- The **studio script** runs with no window, as named hooks. The host asks it for each short span of beats ahead of the
  playhead; it can take back what it answered when something changes.
- **Pages are dumb terminals**: they show the host's state and send requests.
- **Render and log.** The host plays a studio to files and figures with no sound card or display, and logs what it
  applied, refused and played late, so an agent checks its own work.
- **Git is the save and the undo.** One history that records every applied change and is never squashed, on its
  own ref. A save is a tag on it, with a message an agent writes about what changed in the music.
- **Songs** are folders of data inside the studio, kept apart from the instrument so that either can go back in
  time without the other. **MIDI out** for controller lights, a **starter** that is a diagnostics window over a synth with a
  delay, a **guide in each studio**, and a **set-up skill** in place of an installer.

## Capabilities

### New Capabilities

- `studio-host`: the folder, opening it, tracks, windows, applying saved files, bindings, devices, render, log,
  versions, save, the timeline, data files and MIDI out.
- `studio-script`: hooks, the look-ahead, taking answers back, a script that hangs, state and requests, and the
  worked examples.

### Modified Capabilities

- `product-scaffold`: a fourth kind, `studio`, made outside the repository, with its starter and its guide.

## Impact

- New host app beside `src/product-app/`, using `PatchPlayerProcessor` for each track, the scheduler crate, and the
  web view code in `src/juce-web/`. New realtime binding parts in Rust.
- A new runtime package (`web/studio-runtime`) holding React, Vite and the studio API, which the host serves studios
  with. Node is required on the machine (owner: fine for now).
- `scripts/scaffold.py` and templates; `./demo studio`; `scripts/demos.json`, launcher tests, README, a new skill.
- **Not included**, each a later change: third-party plugins on a track (through one adapter); sends, a master
  chain and sidechain; hardening a studio; a computer with the host but without Dandrum's repository; a host that
  needs no Node; a prompt box inside the studio; choosing devices from a page; keeping a script or a page from
  reaching the network; macOS and Windows; rebuilding the groovebox as a studio.
- The groovebox is frozen: no features and no fixes. The scaffold's `instrument`, `effect` and `app` kinds are
  unchanged.
