## Context

An `app` product is `PatchPlayerProcessor` played by `product_app::ProductApp` through a JUCE audio callback, with
the product's page in a web view (`ProductScreenEditor`). The page's `noteOn` reaches the engine on the next audio
block. The engine already takes a note at a frame inside a block (`dandrum_kernel_note_on_at`). The groovebox has its
own sequencer (`src/groovebox-core`), which stays as it is in this change.

## Goals / Non-Goals

**Goals:** sample-accurate playback of notes decided in a page; a page that reloads while the real app plays; a
surface small enough that an agent learns it from one example.

**Non-Goals:** everything listed under "Not included" in the proposal. In particular this does not yet remove the
build for a new product: an app is still scaffolded and compiled once. What no longer needs a build is a change to
what the page plays.

## Decisions

- **Time is in beats.** A note is `{ beat, note, velocity, length }` with `beat` counted from Play and `length` in
  beats. Beats are what sequencers and hosts share (VST3, CLAP and AU all give position in quarter notes), and a
  tempo change then needs no rescheduling. Alternative: seconds or frames, which tie a script to a tempo and a rate.
- **The scheduler knows nothing of patterns.** No loops, swing, steps or songs: those are logic and live in the
  page. This keeps the compiled part fixed while sequencers vary.
- **Notes cross to the audio thread through a bounded queue** filled on the message thread and drained at the start
  of each block into a fixed, sorted list. Nothing on the audio thread allocates or locks. A full list refuses the
  call with how many notes were taken, so a page can tell.
- **A late note plays at once and is counted.** Dropping it would leave holes that are hard to hear the cause of;
  `getTransport` reports the count so a page, a test or an agent can see its look-ahead is too short.
- **Stop fades out over half a second** (owner, 2027-01-01). The list is emptied at once, so nothing new starts.
  The app's output falls to silence over 500 ms with the notes still held, then every sounding note is ended and
  full level returns. The fade is the app host's, applied after the patch renders; the scheduler only says when the
  fade is over. Play during a fade ends the notes and starts at full level at once. Play starts from beat 0. There
  is no pause or seek yet.
- **Devices are the host's to report.** An app's screen reads the audio output and input (name, sample rate, block
  size, channels, input level) and the MIDI inputs, and is told of each MIDI message received, through built-in
  calls. A page only reads them; choosing a device stays in the host.
- **`transportChanged` is sent on play, stop and tempo change, and about 30 times a second while playing**, through
  the existing `ScreenEventPump`. A page schedules from this position, so it must not try to keep its own clock.
- **The helper** (`keepAhead` in the generated client) calls back for each window of beats not yet filled, a bar
  ahead by default. It is plain JavaScript beside the bindings, so a page made without React uses it too.
- **Dev page.** With `--dev`, the app loads `http://localhost:<port>` from the product's Vite server instead of its
  built files, and `./demo` starts that server. Only a loopback address is accepted, and only with the flag, so a
  shipped app never loads a page from the network. Native integration (the bindings) is enabled for that origin
  alone.
- **Apps only.** In a plugin the host owns tempo and position, and convention (VST3, AU, CLAP) is to follow it. A
  scheduler that follows a host's transport is a later change with its own design.

## Risks / Trade-offs

- A page stalled for longer than its look-ahead makes notes late. Mitigation: a bar ahead by default, the late
  count, and a test that stalls the page.
- Logic in the page stops when the window closes. Accepted for this slice; the next one moves logic out of windows.
- Two sequencers exist for a while (this and the groovebox's). The groovebox is rebuilt on this later, or retired.

## Open Questions

Answered by the owner on 2027-01-01: the names stand; Stop fades out over half a second; the starter app is a
diagnostics window that shows audio and MIDI in and out and can play a test sound.

- **The starter's example is removable by its file structure** (owner, 2027-01-01). The diagnostics panel and the
  test sound live in `screen/src/starter/`, with its tests in `screen/tests/starter/`; `Screen.tsx` holds one
  import and one element for them. `patch.yaml` is the simple synth with a delay. Deleting the two folders and that
  line leaves an app that builds and passes its checks with an empty page. Nothing outside those places knows of
  the example, and the scaffold's check fails if a generated or host file names it.

Still open:

1. Whether the diagnostics window should also choose devices, or only show them. Proposed: only show.
2. The app sends no MIDI today, so "MIDI out" is shown as "none" until a product can send notes.
