## Context

See proposal.md for why. What exists: `PatchPlayerProcessor` plays one YAML patch through the Rust engine and
reloads it on save; `product_app::ProductApp` runs one as an app; `ProductScreenEditor` shows a built page in a JUCE
web view with generated bindings; the engine takes a note at a frame inside a block
(`dandrum_kernel_note_on_at`); the groovebox has its own compiled sequencer and is not touched here.

## Goals / Non-Goals

**Goals:** a musician's agent builds a sequencer and its screens in one folder outside the repository; a saved file
is heard or seen without a build; timing is exact however busy a page is; every mistake is answered with a message
that names it.

**Non-Goals:** those listed in the proposal. Also no pause, seek or loop in the transport: looping is logic.

## Decisions

Decided by the owner on 2027-01-01 unless marked *proposed*.

- **A studio folder, nothing compiled.** Layout, *proposed*:

  ```
  my-studio/
    studio.yaml          title, tracks (name, patch), windows (name, page, size), the live track
    patches/*.yaml       one per track
    script/main.ts       the hooks
    pages/<name>/        one React page per window: index.tsx and whatever it imports
    starter/             only in a new studio: see "The starter deletes cleanly"
  ```

  A studio has no `package.json` and no `node_modules`: React, the studio API and Vite come from the host's own
  installation, so a folder stays small, portable and safe to zip.
- **Logic runs in a hidden script.** The host runs `script/main.ts` in a context with no window. Pages are views.
  *Proposed:* that context is a web view that is never shown, so script and pages share one runtime, one bundler
  and hot reload. A hidden web view may have its timers slowed; task 1.1 measures this first, and the fallback is
  a Node process beside the host speaking the same messages. Either way a studio's files do not change.
- **Hooks.** The script calls `studio({...})` once with the hooks it wants. *Proposed* set: `span(from, to)`
  returns the events of that span of beats; `midi(message)`; `message(name, value)` from a page; `start()` and
  `stop()`. The host calls `span` so that a set number of beats ahead of the playhead is always filled; a script
  sets no timers. `publish(state)` sends plain data to every page.
- **Ready-made patterns** (my reading of "prebuilt patterns for implementing hooks"): a library of small pure
  functions that a `span` hook is built from, each with tests and an example: `steps` (a row of steps to events),
  `loop` (repeat a length of beats), `swing`. An agent composes them instead of writing beat arithmetic.
- **The scheduler carries notes and control changes on tracks.** An event is `{ track, beat, ... }`; a note has
  `note`, `velocity`, `length`; a control change has a patch control's `name` and a `value` in its own range. Time
  is in beats from Play, which is what hosts share (VST3, CLAP and AU give position in quarter notes) and needs no
  rescheduling on a tempo change. It knows nothing of patterns.
- **Threads.** Events cross to the audio thread through a bounded queue and are merged into a fixed sorted list at
  the start of each block. Nothing on the audio thread allocates or locks. A full list takes what fits and answers
  with the count.
- **Late events happen at once and are counted**, per kind, so a script, a test or an agent can see its look-ahead
  is too short.
- **Stop fades out over half a second.** The list empties at once; the host's output falls to silence over 500 ms
  with notes held; then notes end, controls keep their last values, and full level returns. Play during a fade ends
  the notes and starts at full level.
- **Tracks.** Each is a `PatchPlayerProcessor` with its patch file, mixed to the output, with a level. MIDI input
  plays the studio's live track straight through Rust, and the script is told of it.
- **Reloading.** A saved patch reloads as Patch Player does now. A saved script is replaced between `span` calls:
  what the old one scheduled plays on, and the new one is asked from the next span. A saved page reloads by itself.
  A mistake in any of them shows a message in every window and the last good version plays on.
- **Git is the save.** `./scaffold new studio` runs `git init` and makes the first commit. Save commits every change
  in the folder with a message; versions are the commits; restoring writes that version's files (all, or one path)
  into the folder as a new change, so history is never rewritten and a restore can itself be undone. The host calls
  the `git` program; without it, saving says so and the studio still plays. The host never pushes, pulls or changes
  a remote.
- **Snapshots around every change** (owner: "a git commit should be made before you select the next patch. once
  it's chosen and applied then make another commit", and "automatic, squashed on save"). Before the host applies a
  change (a saved file it is about to reload, a patch chosen for a track, a restore) it records the folder as it
  is; once the change is applied and working it records it again. *Proposed:* snapshots are commits kept under the
  studio's own ref (`refs/studio/snapshots`), not on the branch, so the branch holds only saved versions. Save
  makes one commit on the branch and starts a new run of snapshots; this is the squash, with no history rewritten.
  A change that fails to apply gets no second snapshot, and the first is the way back.
- **Data files.** The script reads and writes plain YAML files under `data/` through two calls, by name. Writes are
  whole-file and atomic. They are part of every snapshot and version, and an agent may edit them directly: a saved
  data file is given to the script as a changed-data hook.
- **MIDI out.** The script sends a MIDI message to a named output, now or at a beat through the scheduler. An
  output that is not there is reported once, not on every message.
- **The agent works from a terminal beside the studio** (owner). The host has no prompt box; it only watches the
  folder. Skills teach the agent the folder, the hooks and the checks.
- **Node is required for now** (owner). The host starts Vite from Dandrum's installation.
- **Trust.** A script and a page can reach only the studio API: no files outside the studio, no network beyond the
  host's own loopback server.
- **The starter deletes cleanly.** The diagnostics page, the test phrase and the synth-with-delay patch live in
  `starter/` with one line each in `studio.yaml`, `script/main.ts` and the page. Removing the folder and those
  lines leaves a studio that opens with an empty window.

## Risks / Trade-offs

- A hidden web view may not keep time. Mitigation: measured first; the Node fallback is designed for.
- Node is required. Accepted for now; a host with its own bundler is a later change.
- A script that stalls makes events late. Mitigation: a bar of look-ahead by default, and the late counts.
- The groovebox is frozen, so its known crash on closing stays until it is retired.
- The change is named for the scheduler but now covers the host. The name is kept so the history stays in one place.

## Open Questions

None block the first tasks. For the owner, when convenient:

1. The hook names and the three first patterns, above.
2. Where a new studio goes by default. Proposed: `~/Music/Dandrum/studios/<name>`.
3. How long snapshots are kept once a save has gathered them. Proposed: until the next save, then dropped.
