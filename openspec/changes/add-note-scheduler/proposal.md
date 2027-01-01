## Why

The owner's direction (2027-01-01): Dandrum is an API for building your own studio, in a format that is easy for an
LLM to add to. A musician should build their own sequencer and screens by prompting, in TypeScript and React, and
never recompile Dandrum; C++ and Rust are slow to iterate in. Today the only sequencer is compiled into the
groovebox, a scaffolded product must be built before it runs, and a page can only start a note *now*.

## What Changes

- A **studio** is a folder in the musician's own space: patches, one script, pages, and a `studio.yaml` that names
  them. It is a git repository.
- A prebuilt **studio host** app opens a studio folder. It owns audio, MIDI and timing, plays each track's patch
  through the Rust engine, shows each page as a window, and reloads a patch, the script or a page when its file is
  saved. Nothing in a studio is compiled by the musician.
- A **note scheduler** in Rust: a transport in beats, and notes and control changes with the beat each happens on,
  on several tracks. What is handed over ahead of the playhead happens on its exact frame. Stop fades out over half
  a second.
- The studio's **script** runs in the host with no window, so music goes on when a window closes or reloads. It is
  written as named **hooks** ("what happens in this span of beats", "a MIDI message arrived", "a page sent this"),
  and a **how-to guide as a skill** gives worked, tested code for common ones (a step row, a loop, swing, a song
  order) with best practices, for an agent to copy and change.
- **Pages** are React, and are dumb terminals: they show the host's state and send requests. They hold no logic,
  no timing and no state of their own that the music depends on, and nothing a page does is promised on time.
- **Time-critical things are realtime, and composable.** `studio.yaml` wires a controller's knob, fader, pad or key
  to what it does through a small set of parts the host runs on the audio path (a source, optional shaping, a
  target, and when it takes effect), without the script or a page. Mute on the bar, a filter on a knob and a pad
  that plays a note are all the same kind of wiring.
- **Git is the save.** Saving a studio is a commit; its versions are listed; an earlier version of the studio or of
  one file, such as a patch, is brought back without rewriting history. Between saves the host takes a **snapshot**
  before and after every change it applies. Every snapshot is kept: the history is the undo, as far back as the
  studio goes.
- A studio keeps what changes as it is played (steps, knob positions, a song order) in **data files** in its folder,
  which the script reads and writes through the host and git versions with the rest.
- The script can **send MIDI** to an output, to light a controller's pads and follow the playing step.
- The host **renders a studio to a file and to numbers** without a sound card, and keeps a **log** in the studio of
  what it applied, refused and played late. An agent in a terminal checks its own work with these.
- A studio **carries its own guide**: its `AGENTS.md` and skills are written into its repository, so the knowledge
  travels with a fork and its owner can change it.
- A **set-up skill** checks for and installs what a studio needs (git, Node, the host), in place of an installer.
- `studio.yaml` and every call carry a **version**, and every refusal says what would have been right.
- `./scaffold new studio` makes one. The starter is a **diagnostics window** (audio in and out, MIDI inputs, the
  transport, a test sound) over a simple synth with a delay, and everything of that example is deleted by removing
  its folders.

## Capabilities

### New Capabilities

- `studio-host`: what a studio folder is, opening it, tracks and windows, reloading on save, mistakes, devices, and
  saving and versions through git.
- `note-scheduler`: the transport, scheduled notes and control changes on tracks, late and refused events, the fade
  on Stop.
- `studio-script`: the script's hooks, the state it publishes, messages from pages, keeping events ahead of the
  playhead, and the worked examples an agent builds from.

### Modified Capabilities

- `product-scaffold`: a new kind, `studio`, made outside the repository, with a starter that deletes cleanly.

## Impact

- New Rust crate for the scheduler. New host app target beside `src/product-app/`, reusing `PatchPlayerProcessor`
  for each track and the web view code in `src/juce-web/`.
- `scripts/scaffold.py` and templates for the new kind; `./demo studio`; `scripts/demos.json`, launcher tests and
  README.
- A new page-side package for the studio API and the patterns, with its own tests.
- Node must be on the machine that runs a studio, because pages and the script are TypeScript served by Vite. No
  C++ or Rust toolchain is needed once the host is built.
- Not included, each a later change: CLAP and VST3 plugins on a track; tracks that affect each other (sidechain);
  hardening a studio (locked, tested, pinned, packaged); choosing devices from a page; studios shipped as plugins for other hosts; a host
  that needs no Node; a prompt box inside the studio; rebuilding the groovebox as a studio. The scaffold's `app`
  kind is unchanged.
- **The groovebox is frozen from now** (owner, 2027-01-01): no features and no fixes, including its crash on
  closing. Third-party CLAP and VST3 plugins would come to a studio later through one plugin adapter, when needed.
