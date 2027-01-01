## Context

See proposal.md and `docs/vision.md`. Verified in the code by an independent review on 2027-01-01:

- Several `PatchPlayerProcessor`s run in one process, and notes reach the engine on exact frames.
- A patch reload swaps the whole patch: that track's sounding notes and tails are cut, and a block can be skipped.
- Each processor watches its own file, taking about a second to notice a save.
- A JUCE web view on Linux is a WebKitGTK child process started when the component is made, so one that is never
  shown still runs; but it needs a display, and calls are answered only while its visible flag is set.
- Every page today has its own dependencies and is built and embedded; none is served live.

## Goals / Non-Goals

**Done means** (owner): from a new studio, by prompting alone and with nothing compiled, an agent adds a drum track
and a bass track, a sixteen-step page with play, stop and tempo, a filter sweep, and pad lights on a controller.

**Goals:** a saved file is heard or seen without a build; timing never depends on a script or a page; every mistake
is answered with a message that says what would be right; an agent can check its work without ears.

**Non-Goals:** those in the proposal.

## Decisions

Decided by the owner on 2027-01-01 unless marked *proposed*.

### The folder

```
my-studio/
  studio.yaml        version, title, tracks, windows, bindings, the live track
  patches/*.yaml     one per track
  script/main.ts     the hooks
  pages/<name>/      one page per window
  songs/<name>/      one folder per song, data only
  data/*.yaml        what the instrument itself keeps: settings that are not a song
  starter/           only in a new studio
  AGENTS.md, .agents/skills/   the guide, the owner's to change
  tsconfig.json      lets an editor find the API's types; left out of git, as it names where Dandrum is
  .dandrum           where Dandrum is on this computer, for an agent's commands; left out of git as well
  .gitignore         log/, render/, tsconfig.json, .dandrum, half-written data files
```

- A studio has no `package.json` and no `node_modules`. React, Vite and the studio API come from Dandrum's
  `web/studio-runtime`, and Vite's cache is kept outside the studio: Vite's root is the runtime package, and a studio's files are served to it
  by their paths. A page is `pages/<name>/main.tsx`; the host gives it its HTML. "Installed" means, for this change, a built
  Dandrum checkout.
- `studio.yaml` starts with `studio: 1`. Tracks are named, and names are unique.
- **React is the starter, not the contract.** A page is anything that reads state and sends requests over the
  studio API; the starter and the guide use React because it is quick to change.

### Songs

The owner: "this can be used to manage songs as well as studio setups", and chose songs as folders inside the
studio. A song and the instrument it is played on change for different reasons, so they are kept apart:

- A song is a folder under `songs/` holding only data files: steps, knob positions, a song order. No code, no
  patches. The instrument is everything else.
- One song is open at a time. The script reads and writes the open song's data, is told when another is opened,
  and takes back what it scheduled. Which song is open is remembered in `data/`.
- Bringing back one song's folder from any snapshot or version leaves the instrument and the other songs as they
  are; bringing back the instrument leaves the songs. A version's message says which it concerns.
- A song holds only data so that it can later be lifted into a repository of its own and shared apart from the
  instrument, naming the studio version it needs. Not built here.

### Timing, in three tiers

The owner: "the UI should really only be presentation of the rust / c++ state. manipulating controls in the ui
cannot be considered to be 100% realtime, but a midi controller sweeping a filter could", and "exceptions [can be]
made for time critical things to be in c++ / rust, but we should make it as composable as we can".

1. **Realtime, in the host only.** Keys, pads, bindings, and engine scripts (below). Never through the studio's
   TypeScript or a page.
2. **In time, through look-ahead.** The host asks the script for each span of beats so that a quarter of a second
   (*proposed* default) past the playhead is always scheduled. When something changes, the script takes back its
   answers from a beat and is asked again, so a change is heard within the look-ahead and not a bar later. Each
   beat is covered by exactly one live answer. Play asks for the first span before frame 0.
3. **Best effort.** What a page sends is applied when it arrives.

### Realtime bindings

A binding is a short chain the host runs on the audio path:

| Part | First set, *proposed* |
|---|---|
| source | a MIDI control, a note or pad (with how hard), a key range |
| shaping | range, curve, toggle, hold, steps (a knob that picks one of N) |
| target | a track's control, level or mute; a note on a track; play, stop, tempo; a named value the script reads |
| when | at once, on the next beat, on the next bar |

A named value is how the script's logic is steered in time: the host changes it on the bar and the script reads it
in the next span. A part is added only by the project's rule for a new built-in.

### Engine scripts: realtime logic that is still just a file

The owner: "we explored realtime scripting before. scripts that are processed by the engine and not javascript."
The engine already has script modules (`openspec/specs/script-modules`): Rhai source in a patch's YAML, prepared
off the render path, run on the audio path under fixed limits, deterministic, working on events and controls and
keeping their place in the block. They are the realtime way to write logic, and they reload with the patch.

So there are two kinds of script, and the guide must say which to reach for:

| | Engine script (Rhai, in a patch) | Studio script (TypeScript) |
|---|---|---|
| Runs | on the audio path, every block | beside the host, ahead of the playhead |
| Good for | what must answer a hand at once: a chord from one pad, an arpeggio, a ratchet, a knob that moves three things | what is planned: patterns, song order, what a page shows, files |
| Limits | bounded work, events and controls only, no files | never realtime |

A script module is also a **shaping** part of a binding, so a source can pass through the musician's own Rhai on
its way to a target: `through: { script: shapes/square.rhai }` names a file in the studio with the same `process(ctx)`,
which reads `ctx.controls.value` and gives `ctx.control("value", …)`.

Until task 4.3 script modules played only in offline renders, for one reason: the Rhai interpreter takes memory as it
runs and cannot be told where from, and the audio path may not ask the system for any. So each script now reserves
1 MiB when it is prepared, and the engine's own allocator serves the script's thread from there for as long as it runs.
One that wants more is stopped until it is loaded again. A failure is kept in a fixed place that another thread reads,
and the patch plays on. A script stopped at its 10,000 operations had cost at most 0.9 ms (2027-01-01, on Linux); the
one above costs about 1.4 µs. The order in the vision holds: wiring first, a part second, an engine script third, the
studio's TypeScript for what is not time-critical.

### The script

- Runs with no window, in a **Node process** beside the host, which a thread of its own talks to over pipes. Task 1.1
  decided this. Asked every 50 ms for two minutes on Linux (2027-01-01), by one program under one load:

  | Longest time without an answer | Web view never shown | Node |
  |---|---|---|
  | nothing else going on | 51 ms | 51 ms |
  | a busy page in a window | 275 ms, as the window opened | 50 ms |
  | and the message thread blocked for 200 ms at a time | 250 ms (answers took up to 200 ms) | 50 ms |

  All a web view answers passes through the message thread, so opening a window alone can use up the quarter of a
  second scheduled ahead. Node also runs the render and serves the pages, so there is one runner and not two, and a
  script that hangs is stopped by ending its process.
- `studio({...})` gives the hooks: `span(from, to)`, `midi`, `request(name, value)`, `value(name, v)` for a bound
  value, `data(name)`, `start`, `stop`. Calls: `publish(state)`, `retake(fromBeat)`, `setLevel`, `play`, `stop`,
  `setTempo`, `readData`, `writeData`, `sendMidi`, `random()`, `apiVersion`.
- A hook that does not answer within two seconds is stopped and the script restarted; what was scheduled plays on.
- **Worked examples, not a library** (owner: "a dev how to guide with worked code examples, best practices etc. a
  skill would work well"). This departs from the vision's "when many studios write the same thing, it is a missing
  block", on purpose: an example the owner can change beats a library they cannot. An example is promoted into the
  API when it has stayed unchanged in real studios.

### Applying a saved file

- The host does all the watching, batching saves that land within 300 ms, so a change across several files is
  applied once.
- A patch: that track's sound and tails are cut and the new patch plays from the next event. Applied within a
  second of the save. The track's events for a skipped block happen in the next.
- The script: the new one replaces the old, which is the same as taking back from just past the playhead.
- `studio.yaml`: tracks, windows and bindings follow the file. Events waiting for a removed track are dropped and
  logged.
- A mistake shows in every window and in the log, and the last good version plays on.

### Stop

The host multiplies its output by the scheduler's falling level, and when the fade is over it resets every track,
so release tails and echoes do not come back at full level. Keys played during the fade fade with it.

### Render and log

- `dandrum-studio render <folder> --bars N` needs no sound card and no display. It runs the hooks in Node
  as they run live, in lockstep: it never renders past a beat the script has
  not answered. It writes each track and the mix, figures over time and every event's frame into `render/`.
- A render sends no MIDI and writes no data files. `random()` is seeded, so a script that uses it renders the same
  twice.
- `log/studio.log`: one line for each applied change, refusal, late event and hook error. Kept to 1 MB with one
  older file.

### Git

Decided by the owner over several rounds on 2027-01-01, ending with: "you could elect not to squash things at all.
things are still saved. tags could be set every major change."

- **One history, never squashed.** The timeline is a chain of snapshots on its own ref (`refs/studio/timeline/main`),
  written with its own index, so the host never touches the studio's branch, the staging area or a merge an agent
  has in progress. One snapshot when the studio opens, one after each applied change, and one before and after
  anything the host itself changes (a restore). A saved file is already on disk when the host sees it, so "before"
  for those is the snapshot after the previous change. Nothing is ever rewritten or dropped.
- **A save is a tag.** Saving takes a snapshot if anything has changed and puts an annotated tag on it, with a name
  and a message. The saved versions are the tags; the timeline between them is the fine detail. Tags show in every
  git tool and on GitHub, and pushing a tag carries the snapshots behind it, so versions travel without any special
  set-up. A version's name is its date and a few words from its message (`2027-01-01-verse-works`), with a number added if
  that is taken, because a counter such as `v3` would mean different things in two copies of a studio and git
  cannot reconcile two tags of one name.
- **The agent writes the message** (owner: "an agent could actually give some good insight into what changed").
  `dandrum-studio changes` lists what has changed since the last version: the files, their differences and the
  snapshots with their times. The guide tells the agent to save with a message that says what changed in the music
  ("bass follows the new chords; hats swing harder"), not which files. A save with no message, from a page or a
  pad, gets a plain list of the changed files; an agent can add a note to that version later.
- **Restore** writes a version's or a snapshot's files (all, or one path) into the folder, which is then one more
  snapshot. So a restore can itself be undone.
- **The branch is the musician's.** The host never commits to it. Someone who wants ordinary commits makes them;
  the timeline does not care. The cost, *for the owner to know:* a fresh clone checks out the branch, which may be
  older than the newest version, so on opening a studio whose files are unchanged from an older version the host
  says a newer one exists and offers to bring it back.
- **Room for experiments, later** (owner: "you could literally branch off a part that you're experimenting with
  and build from there. go back if you don't like it... maybe get AI to merge in a nice patch or change
  elsewhere"). Not built here, but two choices now keep it open. The timeline's ref is
  `refs/studio/timeline/main`, so further lines can sit beside it. And a snapshot that follows a restore records
  which snapshot it came from, so the history is already a tree and not a rewritten line. What this change does
  give: going back to any point and carrying on from it, and bringing one file, such as a patch, from any point.
  What a later change adds: named lines of experiment that can be switched between while playing, and an agent
  merging a change from another line or from another studio.
- **What git is poor at, and what is done about it:**
  - *Audio.* Git keeps every version of a changed file whole, and nothing here is ever dropped, so samples and
    recordings would grow a studio without limit, and hosting sites refuse files over about 100 MB. In this
    change the host writes a warning to the log and every window when a file over 10 MB (*proposed*) enters a
    snapshot. A later change keeps large audio outside the snapshots, referenced by name and checksum so that a
    version still knows which sample it used.
  - *No way out of "kept for good".* A sample that may not be shared, or a password, saved once is in the history
    for ever. `dandrum-studio forget <path>` is the one deliberate exception: it rewrites the timeline and the
    versions without that path, says how many snapshots and versions it changed, and needs the path typed again
    to confirm. Nothing else ever rewrites history. What was forgotten is known by its content and never recorded
    again. No rule is added to `.gitignore`, as it would outlast the file and silently keep out new work of that
    name.
  - *A clone gets less than the whole.* It brings the versions and the snapshots leading to them, but not what
    follows the newest version or lines that were gone back from; those travel only if the timeline's ref is
    pushed. `dandrum-studio check` says when a studio has a remote that is not set to receive the timeline, with
    the command that sets it.
  - *Ignore rules.* Only the studio's own `.gitignore` decides what a snapshot leaves out. The person's global
    ignore file is not used, or a studio would be recorded differently on two computers.
  - *Housekeeping.* Thousands of small snapshots leave loose files in `.git`; the host runs git's maintenance in
    the background when the studio closes.
- Host snapshots and tags use a fixed identity, run no hooks and are never signed, on a background worker, one at a
  time. The host never pushes, pulls or touches a remote.

### The rest

- **Data files:** whole-file, atomic. The host's own writes do not call the `data` hook; a save from outside does, and
  the script is then asked again for what is to come. A name is the open song's file (`steps`), or with `data/` in
  front the instrument's (`data/settings`). Reading and writing are plain calls and not promises, as the script has a
  thread of its own. In a render what is written stays in memory, where the script reads it back.
- **There is always an open song**, so a script need not ask: a studio with none yet has `first`, whose folder is made
  by the first write. `data/open-song.txt` names the open one; a change to it from outside opens that song.
- **MIDI out:** handed to the output stamped with the time of its frame. Lights lead or trail the sound by the
  devices' latencies; not corrected here. A planned message is an answer of the span hook like a note, and travels
  through the same scheduler, so that taking back and Stop hold for it too; `sendMidi` sends one at once. An output is
  opened when a message first names it, so `studio.yaml` has no list of them. A thread of its own hands them on, as
  the session may be busy loading a patch. Planned messages are of one to three bytes; longer ones go only at once.
- **Trust:** the API refuses paths outside the studio, and the host's server answers only this computer. Keeping a
  script or page from the network is not enforced yet and is not claimed.
- **Set-up** (owner: "a setup skill could install the right components rather than a full-on installer"):
  `dandrum-studio check` reports each need, found or not, with the command that provides it.
- **The guide lives in the studio** (owner). The scaffold writes it once and never again.
- **Hardening**, later: locked against reloads, its tests passing, host version pinned, a render that matches a
  recording. Nothing here prevents it.

## Risks / Trade-offs

- The slice is large. Tasks are ordered so something plays after section 3, and sections 6 to 8 can each be cut
  off into a later change without changing a studio's files.
- The timeline between two versions is invisible to ordinary git tools unless asked for; the versions are not.
- One WebKit process per window, and one Node process for the script.
- A studio kept in a folder that a cloud service syncs can have its `.git` corrupted; the check warns of it.
- Git merges YAML as text and can produce a patch that reads well and is broken. Merging is a later change, done
  by an agent and checked with the render.
- Git is a separate program, at tens of milliseconds a call. Fine off the audio thread; a git library inside the
  host could replace it later.

## Open Questions

For the owner; none blocks sections 1 to 5.

1. None on git: one history, tags for versions.
2. The first set of binding parts, and the hook and call names.
3. Where a new studio goes by default. Proposed: `~/Music/Dandrum/studios/<name>`.

## Independent review

Two reviewers, one for sound and timing and one for files and history, passed the same commit, `ee2eb2bc`, on
2027-01-02 after several rounds. The full suite passed on that code but for `web-live-renderer` and
`web-live-stalled-replies`, which failed before this change. Nobody has yet tried it on macOS or Windows, and the
controllers' pad tables have not been tried on the hardware.

Known and left as they are, all small:

- A knob turned while its track is silent, as the sound card does not suit it, is forgotten when the right card is
  back. A default saved in that time is not heard until the patch is saved again or the studio opened again.
- A scheduled change that a patch refuses, as its range does not hold the value, still counts as a move, so the
  control does not follow the patch's next default.
- A control moved in the instant in which a patch is swapped can be lost, and a hand-held live key is silent after
  the sound card's rate changes until it is pressed again.
- Bringing back an older version brings back its `.gitignore` too. A rule against a forgotten file that was written
  since is gone then, and the file is recorded if it has changed.
- If `forget` is interrupted, the file is then edited and `forget` is done again, the edited file is recorded by the
  next save, although the command says that it is not.
- A forgotten file that stays in the folder is read again at each recording: 4.5 s for 300 MB. Naming it in
  `.gitignore` avoids it.
- A file under the path that cannot be read stops `forget`, which names it. A forgotten link that leads nowhere is
  not mentioned as still there.
- A power cut while git writes can leave `studio-index.lock`, and nothing is recorded until it is deleted. The
  message names it.
