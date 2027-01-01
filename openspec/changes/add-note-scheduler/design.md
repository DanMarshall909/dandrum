## Context

The engine starts a note at a frame inside a block (`dandrum_kernel_note_on_at`), and `PatchPlayerProcessor` passes
MIDI sample positions through to it. Controls have no such path: `processBlock` reads each knob once a block, and
`LivePatch::fillControl` glides the value over 10 ms into a per-sample buffer that already exists. The groovebox's
sequencer is a pattern player and is not reused.

## Goals / Non-Goals

**Goals:** exact, repeatable timing for events handed over ahead of time; nothing on the audio thread that
allocates or locks; everything measurable in a test with no device.

**Non-Goals:** patterns, loops, swing, pause, seek (all logic, which lives in a studio's script); MIDI out; the
host app; following a DAW's transport.

## Decisions

- **Time is in beats from Play.** Hosts share this (VST3, CLAP and AU give position in quarter notes), and a tempo
  change needs nothing rescheduled.
- **A beat maps to one frame by one rule.** The position is worked out from the frames rendered since the last
  tempo change, never added up block by block, so block size cannot move an event. An event happens on the first
  frame whose position is at or past its beat.
- **Events.** A note: track, beat, note number, velocity, length in beats. A control change: track, beat, control,
  value. A ramp: a control change with a length in beats, moving evenly from the control's value at that moment.
  A track and a control are small numbers here; names belong to the host.
- **Scheduled control changes glide** with the patch's usual 10 ms smoothing, as a knob or a bound controller does
  (owner: a controller on a filter is the realtime case, so a scheduled change should sound the same). A ramp is
  the way to sweep, so a bar-long filter sweep is one event and not hundreds.
- **Taking events back.** `clear(track, from beat)` drops what waits at or after that beat on one track or on all.
  A note that has started still ends on time. This is what lets a short look-ahead be rewritten when the musician
  changes something, and what a script reload uses.
- **Threads.** Events cross to the audio thread through a bounded queue and are merged into a fixed sorted list at
  the start of a block. *Proposed* size: 4,096 events. A call that would overfill takes what fits and says how many.
- **Late events happen at once and are counted**, per kind. A late note still lasts its whole length.
- **Stop.** Waiting events are dropped at once. The scheduler then reports a level that falls evenly from 1 to 0
  over half a second (owner's choice), with notes held; the host multiplies its output by it. At the end the
  scheduler ends its notes, says the fade is over so the host can reset each track (otherwise release tails and
  echoes return at full level), and the position is 0. Play during the fade ends the notes and brings the level
  back to 1 over 5 ms, so there is no click.
- **The control path in Patch Player** is a list of (frame, control, value, ramp length) for the block, applied in
  `fillControl` ahead of the knob's value. A control set this way keeps that value until a knob or a bound source
  moves it.

## Risks / Trade-offs

- A scheduled control and a knob on the same control can fight. The last to move wins; recorded, not prevented.
- A fixed list can fill. It is reported, and the host's look-ahead is short, so the list stays small in practice.

## Open Questions

- The list's size (4,096) and the 5 ms return are proposals; neither blocks a task.
