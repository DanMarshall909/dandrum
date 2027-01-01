## Why

The owner's direction (2027-01-01): Dandrum is an API for building your own studio, in a format that is easy for an
LLM to add to. A musician should be able to build their own sequencer by prompting, without recompiling Dandrum. The
groovebox is a demo of what can be built, not the product.

Today that fails for anything that plays in time. A scaffolded app can only start a note *now*, from its page, so a
sequencer written in a page would be as loose as the page's timers. The one sequencer that exists is compiled into
the groovebox in Rust and C++: adding a song order to it meant changing Dandrum. And a page change is only heard in
the real app after `npm run build` and a compile.

This is the first slice of the new direction. It proves two things and nothing more: that logic in a page can play
in time through a small, fixed Rust scheduler, and that the page can be changed while the real app plays.

## What Changes

- A **note scheduler** in Rust: a transport (tempo, play, stop, a position in beats) and a bounded list of notes
  with the beat each starts on. Notes handed over ahead of the playhead start on their exact frame, whatever the
  page is doing by then.
- Built-in screen calls for an `app`: `play`, `stop`, `setTempo`, `getTransport`, `schedule` and `clearScheduled`,
  and an event `transportChanged`. They are declared and generated like the other built-in calls.
- A small page-side helper that keeps a window of beats ahead of the playhead filled, so a page writes "what plays
  in this bar" and not timers.
- `./demo <app> -- --dev` shows the page from its Vite dev server in the real app, with real audio. A saved change
  to the page is heard without a build.
- The starter app becomes a **diagnostics window**: the audio output and input, the MIDI inputs and what they last
  sent, the transport, and a test sound. The test sound is a short phrase played through the scheduler with that
  helper, so it is also the worked example an agent copies. Its patch is a simple synth with a delay on it, so that
  hearing it shows that synths and effects work.
- Everything of the starter's example sits in one folder of the page and one patch file, so starting your own app
  is deleting that folder and one line.
- Stop fades what is sounding to silence over half a second.

## Capabilities

### New Capabilities

- `note-scheduler`: the transport, scheduling notes ahead, what happens to late notes and a full list, and the
  screen calls for them.

### Modified Capabilities

- `product-scaffold`: an app can show its page from a dev server; an app's screen can see its devices; the starter
  app's page shows diagnostics and plays a test sound in time.

## Impact

- New Rust module for the scheduler (no DSP, no screen code), called from the app host's audio callback before the
  patch renders.
- `src/product-app/`, `src/patch-player/ProductScreenEditor.*`: the transport calls, and the dev-server page.
- `scripts/scaffold.py`, `scripts/scaffold-templates/`, `products/starter-app/`: built-in calls, the helper, the
  starter page and its tests.
- Not included, and each a later change: tracks and plugin hosting outside the groovebox; sequencer logic that
  keeps running with every window closed; several windows; a host that opens a studio folder with nothing built;
  saving and undo in the host; an offline render of a whole studio; the scheduler in instrument and effect plugins,
  where the host's transport must lead; rebuilding the groovebox on this.
