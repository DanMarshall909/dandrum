## Context

See proposal.md for why. What exists: `PatchPlayerProcessor` plays one YAML patch through the Rust engine and
reloads it on save; `product_app::ProductApp` runs one as an app; `ProductScreenEditor` shows a built page in a JUCE
web view with generated bindings; the engine takes a note at a frame inside a block
(`dandrum_kernel_note_on_at`); the groovebox has its own compiled sequencer and is not touched here.

## Goals / Non-Goals

**Done means** (owner): from a new studio, by prompting alone and with nothing compiled, an agent adds a drum
track and a bass track, a sixteen-step page with play, stop and tempo, a filter sweep, and pad lights on a
controller.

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
- **The page is a dumb terminal** (owner: "the UI should really only be presentation of the rust / c++ state.
  manipulating controls in the ui cannot be considered to be 100% realtime, but a midi controller sweeping a filter
  could"). Three tiers of timing follow:
  1. *Realtime, in Rust and C++ only:* keys, pads and bound controllers. They never pass through the script or a
     page.
  2. *In time through look-ahead:* what the script schedules.
  3. *Best effort:* anything a page sends. It is applied when it arrives and is never promised on a frame.

  The state a page shows is held by the host. The script publishes into the host, and a page only reads from it;
  a page draws a control from the host's value, not from its own last gesture.
- **Realtime bindings, built from parts** (owner: "there could be exceptions made for time critical things to be
  in c++ / rust, but we should make it as composable as we can so that we can provide a wide range of this kind of
  functionality out of the box"). A binding in `studio.yaml` is a short chain the host runs on the audio path:

  | Part | First set, *proposed* |
  |---|---|
  | source | a MIDI control, a note or pad (with how hard), a key range |
  | shaping | range, curve, toggle, hold, steps (a knob that picks one of N) |
  | target | a track's control, level or mute; a note on a track; play, stop, tempo; a named value the script reads |
  | when | at once, on the next beat, on the next bar |

  Any source may feed any target through any shaping, so a new behaviour is usually new wiring and not new Rust.
  A part is added to the host only by the project's rule for a new built-in (time-critical, reusable across many
  studios, awkward in a script, testable). The last target, a named value, is how a script's logic is steered in
  time: the host changes the value on the bar, and the script reads it when it answers the next span. Bound
  controls use the patch's usual smoothing, and scheduled control changes glide the same way. The script and the
  pages are told each value afterwards.
- **Hooks.** The script calls `studio({...})` once with the hooks it wants. *Proposed* set: `span(from, to)`
  returns the events of that span of beats; `midi(message)`; `message(name, value)` from a page; `start()` and
  `stop()`. The host calls `span` so that a set number of beats ahead of the playhead is always filled; a script
  sets no timers. `publish(state)` sends plain data to every page.
- **Patterns are a guide, not a library** (owner: "a dev how to guide with worked code examples, best practices
  etc. a skill would work well"). A skill holds short worked examples of hooks (a step row, a loop, swing, a song
  order, pad lights) with the rules that keep them correct, such as giving the same events however time is divided
  into spans. Each example is a real file that a test runs, so the guide cannot drift from the API. The API itself
  stays small; an agent copies an example into the studio and owns it from then on.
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
- **Tracks.** Each is a `PatchPlayerProcessor` with its patch file, mixed to the output, with a level the script
  sets (owner: level per track is enough for now; effects live in each track's patch). MIDI input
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
  is; once the change is applied and working it records it again. The owner then chose to **keep the whole
  history**: "it's the ultimate undo and allows people to go back in time". So nothing is squashed or dropped,
  which replaces the earlier "squashed on save". Every snapshot is an ordinary commit on the studio's branch with
  a message the host writes ("before: reload patches/bass.yaml"), and a save is a commit with the musician's
  message, marked as a save. "Versions" lists the saves; the timeline lists everything. History is never
  rewritten. A change that fails to apply gets no second snapshot, and the first is the way back. A snapshot with
  nothing changed is not recorded.
- **Data files.** The script reads and writes plain YAML files under `data/` through two calls, by name. Writes are
  whole-file and atomic. They are part of every snapshot and version, and an agent may edit them directly: a saved
  data file is given to the script as a changed-data hook.
- **MIDI out.** The script sends a MIDI message to a named output, now or at a beat through the scheduler. An
  output that is not there is reported once, not on every message.
- **The agent works from a terminal beside the studio** (owner). The host has no prompt box; it only watches the
  folder. Skills teach the agent the folder, the hooks and the checks.
- **Node is required for now** (owner). The host starts Vite from Dandrum's installation.
- **Render and log, so an agent can check its work.** `dandrum-studio render <folder> --bars N` plays the studio
  with no device and as fast as it can, with the script answering spans as it does live, and writes a WAV for each
  track and the mix with the same figures the sound workbench gives (level, peak, brightness over time) and every
  event's frame. The host also appends to `log/studio.log` in the studio, one line each: what it reloaded, what it
  refused and why, late events, hook errors. The log is not versioned (`.gitignore`).
- **The guide lives in the studio** (owner: "agent knowledge can live in people's own repos which is where their
  studios should live"). `./scaffold new studio` writes `AGENTS.md` and `.agents/skills/` into the studio, with the
  worked examples beside them. Dandrum keeps the reference copy the scaffold writes from, and its tests run against
  that copy. A studio's guide is its owner's to change; nothing regenerates it.
- **Set-up is a skill, not an installer** (owner: "most people use AI now. a setup skill could install the right
  components"). `dandrum-studio check` lists each thing a studio needs (git, Node and its version, the host's own
  files, an audio device), whether it was found, and the command that would provide it. The skill runs it, installs
  what is missing with the person's agreement, and runs it again.
- **Versions.** `studio.yaml` starts with `studio: 1`. The API a script and a page use has a version they can read;
  a studio written for a later one is refused with both versions named.
- **Refusals teach.** The reader is usually an agent. Every refusal names what was given, where, and what would
  have been accepted.
- **Room to harden later** (owner: "a workshop that can be hardened into a more serious product"). Not built here.
  *Proposed* meaning, so the folder allows for it: reloading locked, the studio's own tests passing, the host's
  version pinned in `studio.yaml`, and a render that matches a recorded one.
- **Trust.** A script and a page can reach only the studio API: no files outside the studio, no network beyond the
  host's own loopback server.
- **The starter deletes cleanly.** The diagnostics page, the test phrase and the synth-with-delay patch live in
  `starter/` with one line each in `studio.yaml`, `script/main.ts` and the page. Removing the folder and those
  lines leaves a studio that opens with an empty window.

## Risks / Trade-offs

- A hidden web view may not keep time. Mitigation: measured first; the Node fallback is designed for.
- Node is required. Accepted for now; a host with its own bundler is a later change.
- A long session makes thousands of small commits. Git handles this; the timeline must page and search.
- A script that stalls makes events late. Mitigation: a bar of look-ahead by default, and the late counts.
- The groovebox is frozen, so its known crash on closing stays until it is retired.
- The change is named for the scheduler but now covers the host. The name is kept so the history stays in one place.

## Open Questions

None block the first tasks. For the owner, when convenient:

1. The hook names and the three first patterns, above.
2. Where a new studio goes by default. Proposed: `~/Music/Dandrum/studios/<name>`.
3. None on snapshots: they are kept for good.
