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

### Settled while building

- **Play always starts from beat 0**, also while playing, as the groovebox's does: sounding notes end and waiting
  events stay for their beats of the new run. A host that wants none of them clears first.
- **Rounding.** A beat worked out in floating point (0.1 + 0.2) keeps its frame: beats are compared with an allowance
  of a billionth of a beat, far less than a frame.
- **An event takes room in the list until it is over**, so a note does while it sounds and a ramp while it moves. That
  bounds everything the audio thread holds. Room that is taken back is free again after the next block.
- **Refused is counted from the first that does not fit or makes no sense**, such as a negative beat or a velocity of
  0. The answer is always how many were taken, counted from the first.
- **A ramp is handed to the track once**, with its length in frames. When the tempo changes on the way the track is
  given the same value again with the frames that are left, and so still arrives on its beat. Stop and Play
  end a ramp at once and leave the control where it is (owner: "just plain kill it"), so a sweep never runs into the
  next Play. A control whose knob has taken over is not ramping, and is left alone.
- **Starting again with new events** is `stop`, `schedule`, `play`. A block may fall between any two calls, so events
  scheduled before `stop` would play in the old run.
- **Playback stands still during the fade**, and after it the level stays at 0 to the end of that block, as a host can
  reset its tracks only between blocks. From the next block it is 1, so keys are heard while stopped.
- **What one block costs.** Measured on the development machine (release build, other work running, slowest of 20), for
  a block of 64 frames at 48 kHz, which lasts 1,333 µs: 64 notes starting beside 64 that sound took 15 µs, and 512
  beside 512 took 248 µs. A whole list of 4,096 in one such block took about 5,000 µs and would be heard as a gap. A
  look-ahead of a quarter of a second does not come near that.
- **Patch Player is asked twice.** `controlError(name, value)` gives the message and may take its time; `setControlAt`
  is for the audio thread and only answers yes or no. It looks the control up by name, so a number cannot point at
  another control after a patch is reloaded. A frame past the end of a block waits for the block it is in.
- **A reloaded patch starts at its knobs**, not at a value a scheduled change left. `add-studio-host` decides whether
  a track should be given its last values again.

## Risks / Trade-offs

- A tempo change gives a moving ramp again, which takes a control back from a knob that was turned during the ramp.

- A scheduled control and a knob on the same control can fight. The last to move wins; recorded, not prevented.
- A fixed list can fill. It is reported, and the host's look-ahead is short, so the list stays small in practice.

## Proven at the end

On `54b76ea4`, 2027-01-01:

- All 142 CTest tests were run: 140 pass. `web-live-renderer` and `web-live-stalled-replies` fail every time ("Actual
  live scope lost the selected signed amplitude"). Their program is built from no file that this change touches, and
  the run before this change skipped them for want of a display.
- Mutation tests of the crate (cargo-mutants 27.1.0, unit tests, 2 minutes): 232 mutants, 152 caught, 66 timed out, 11
  did not compile, 3 survived. Tests added since catch the three. The clamp of the longest ramp came after that run
  and has a test of its own.
- An independent review passed the exact code.

Stop and Play ending a ramp came afterwards (tasks 1.8 and 2.2). On `e12e2263` the whole suite gave the same result, 140
of 142, the mutants of the changed functions were all caught, and the review passed the change.

## Open Questions

- The list's size (4,096) and the 5 ms return are proposals; neither blocks a task.
