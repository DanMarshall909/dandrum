## Context

See proposal.md for why. The sequencer (`src/groovebox-core/src/sequencer.rs`) has one selected track. Every MIDI input goes
to it, `held` and `recorded` have one entry per key number, and undo holds one pattern. `GrooveboxDevices` drops the name of
the device that sent a message, and only turns on new devices when the app has no saved settings.

### What the DDJ-SX2 sends

Measured on the owner's controller on 2026-12-30, 35 hits on the left pads in Velocity Sampler mode (SHIFT + SAMPLER), and
compared with Pioneer's "List of MIDI Messages":

- A hit sends its strength as one controller message (112 to 119, by pad), then a note with a fixed velocity of 127.
- The note came 0.4 to 2 ms after the strength in 32 hits, and about 31 ms after it in 3.
- Soft hits had a strength of 1 to 2, medium 16 to 48, hard mostly 83 to 127.
- The left and right pads change mode separately. The right side was in Hot Cue mode and sent no strength.
- Knobs send 14 bits as two controller messages. BEATS knobs send relative steps (from the list, not measured).
- The pads of decks 3 and 4 use other channels than those of decks 1 and 2 (from the list).

An open mapping for Mixxx (github.com/tildearrow/mixxx-pioneer-ddj-sx2) sets pad colours with the velocity of the pad's own
note: 0 is off, 1 to 62 go round the colour wheel from blue through green, yellow, red and magenta, and 64 is a light blue.
There is no brightness. This is not tried on the owner's controller yet.

## Goals / Non-Goals

**Goals:** the same movement always does the same thing; everything works while the loop plays; no delay added to a hit.

**Non-Goals:** a system for mapping any controller. The DDJ-SX2 is one table of constants; a second controller would show what
such a system needs. Knobs for each drum sound need values for each note, which the pattern does not have.

## Decisions

- **The mode is the kind of the selected track**, not a separate setting. Mode and track can then never disagree, and the
  project file needs only `kind: drums` on a track. The alternative, a free mode, allows drums pads on a bass track.
- **Steps mode is a use of the pads, not a kind of track.** It is entered by pressing the selector knob and left the same way, so
  one hand chooses the sound and the mode with one control. It shows the sound last hit, which the step buttons on the panel
  also use, so that both always show the same steps.
- **Each hand has half a bar.** The first half is on the right pads and the second on the left, as the owner asked. On each side the
  upper row is the first beat and the lower row the second. The core has this order as one constant, so that swapping the
  sides is one change. Drum sounds count from the lower left instead, as on an MPC.
- **The strip jumps and the wheel steps.** The strip gives an absolute place, so the same spot is always the same part of the loop.
  The wheel is relative and has touch, so the cursor exists only while a hand is on it. This keeps knobs honest: they
  change one step only while the wheel is touched, using the step editing that the sequencer has.
- **The wheel plays all drums on a step**, not only the chosen one, as scrubbing does in a DAW. It also sounds while the loop plays.
- **Sixteen steps for one turn of the wheel** to begin with, one constant, set by ear once the wheel is measured.
- **The strength of a hit is the velocity of its step.** This gives accents without another control.
- **Faders and LOAD follow the printed numbers**, 3, 1, 2, 4 from left to right, because the owner knows them from DJing. Tracks 5
  to 8 have no fader. A second bank would leave the faders at places that are wrong for the other bank.
- **LOAD opens a list instead of loading at once**, and the list stays open. Trying ten sounds is then ten turns and presses of one
  knob. While it is open the selector belongs to it, and the lit LOAD button shows that.
- **Loading makes the new instrument beside the old one** and then exchanges them, as the chain does now, so nothing stops.
  Knobs assigned to parameters of the old instrument lose their assignment, because the parameters are gone.
- **A patch is a Patch Player whose saved settings name the file.** The Patch Player already reads the file that its state names,
  so it needs no change. The app writes that state for the CLAP version, where it is not wrapped as in VST3. The eight knobs
  are assigned to the player's first eight knobs. The folders are the examples and one that the user chooses, saved per app.
- **Colours follow the circle of fifths, not the order of the keys.** With the order of the keys, C and C sharp would look alike
  although they clash. In fifths, a scale of seven notes is one unbroken half of the wheel, so notes from outside it stand
  out. The colour belongs to the note and not to its place in the scale, because the owner wants the colour to name the note.
- **A playing pad goes dark in Synth mode**, since the pads have no brightness and another colour would be another note. The
  running light in Steps mode does the same.
- **Drums have no note colours.** Their note numbers only name sounds, so a colour in fifths would show relations that do not
  exist. The modes are then easy to tell apart: Drums is dark until hit, Synth is a rainbow, and Steps is red as on a TR-909.
- **Names beside the colours on the panel**, for players who do not see all colours.
- **New projects start with track 1 as drums and the rest as synths.** Files without a kind have synth tracks, so that
  existing songs open unchanged.
- **Input has a source: pads, keyboard or panel.** The app turns each device's messages into actions before they reach the
  sequencer, and the sequencer keeps held and recorded keys for each source. Two sources can then hold the same note on
  different tracks. Without this, a pad would cut off a key of the same number.
- **The controller table lives in the Rust crate**, as a function from message to action. It can be tested without a device,
  and the JUCE side only names the device and passes bytes.
- **A pad starts on its strength message** and the note message that follows is ignored, unless no strength came before it.
  This removes the 31 ms that some notes are late. Release still comes from the note message.
- **Pads mean the same in every pad mode and on every deck.** The mode buttons then cannot break muscle memory; they can only
  lose the strength. If a message can put both sides in Velocity Sampler mode, the app sends it when it connects; if not,
  the panel says which buttons to press.
- **Sensitivity is a curve with a floor of 20**, one app setting. The owner's soft hits, 1 to 2 of 127, are inaudible as they are.
- **Holds are holds.** Repeat and Erase end on release. A double tap to lock is left out: it would delay or confuse fast use.
- **Capture reuses recording.** Notes played go to a fixed ring with their loop time, and Capture passes the last pass through
  the same function as live recording. Undo grows from one pattern to one pattern change, which covers both tracks already.
- **Keep takes what a save would write**, held in memory: the song and each plugin's state. Go Back loads state into plugins
  that are still there and creates only those that are gone, off the audio thread. The song and the plugins change in one
  audio block where the plugin allows it.
- **Lights follow the view** that the panel already polls, and send only changes, on the message thread.

### Places on the DDJ-SX2

| Control | Use |
|---|---|
| Pads, both sides | the 16 pads; lower rows are pads 1 to 8 from left to right, upper rows 9 to 16 |
| KEY LOCK (the note symbol), either side | mode, lit in Synth mode |
| Selector knob, top centre of the mixer | turn: drum sound; press: Steps mode on or off. While a LOAD list is open: move and choose |
| Channel faders 1 to 4 | volume of tracks 1 to 4 |
| LOAD 1 to 4 | list of instruments for tracks 1 to 4; then turn and press the selector knob |
| FX1 1, 2, 3, BEATS, then FX2 1, 2, 3, BEATS | knobs 1 to 8 |
| PLAY/PAUSE and CUE, either side | play or stop; back to the first step |
| FLIP REC and FLIP START, either side | record; Capture |
| AUTO LOOP, 1/2X, 2X, either side | Repeat while held; half and double rate |
| LOOP IN, either side | Erase while held |
| PARAMETER left and right, either side | Go Back; Keep. With SHIFT: octave down and up |
| NEEDLE SEARCH strip, either side | Steps mode: the part of the loop |
| Right jog wheel | Steps mode: the cursor; the left one has no use yet |

Except for the jog wheels, controls that exist on both sides do the same on both, so that either hand can hold while the other plays.

## Risks / Trade-offs

- [Some controls may not send what Pioneer's list says] → The first task records each one before code depends on it.
- [Go Back while playing can click or pause, because some plugins load state slowly] → State is loaded only where it differs.
  Measured with Dandrum's plugins, and the result is written here.
- [Three uses of the pads could be confused] → Steps mode has its own way in and out, its running light is unlike the other two, and
  Drums and Synth stay on their own button.
- [Making a plugin blocks the message thread, so lights and the panel wait] → The sound does not. The panel says that it is loading.
- [Plugins cannot be found while no scan has run] → The list then says how to scan, and still has the patches.
- [Reading the state of every plugin for Keep takes time on the message thread] → The audio does not wait for it, as when saving.
- [A pad's strength could come without a note] → The pad's release also ends a note that started from strength alone; if
  neither comes within two seconds the note is ended.
- [Pad 16 levels and per-drum knobs are expected by MPC users] → Named as not included, and the pattern format can add them later.

## Migration Plan

Project files keep version 1; `kind`, `scale`, `root` and `octave` are optional. An older app refuses a file that has them, with
a message naming the key, as it does today for any unknown name.

## Open Questions

- Whether 12 colours look different enough on the pads. The table can be tuned by eye if the order round the wheel stays.
- Whether the cursor's blinking is clear enough beside the running light. The owner judges it on the controller.
