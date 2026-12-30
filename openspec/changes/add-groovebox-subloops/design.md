## Context

See proposal.md for why. A pattern holds, for each track, a fixed array of 64 steps (`TrackPattern` in
`src/groovebox-core/src/pattern.rs`). A bar is four beats everywhere (`TICKS_PER_BAR`). Sizes are fixed so that recording
on the audio thread never allocates. Undo keeps a copy of one pattern.

`add-groovebox-pads` gives the pads, the modes, Steps mode, note colours, Capture, Keep and Go Back. This change builds on it.

## Goals / Non-Goals

**Goals:** every action works while the loop plays and without a screen; one rule for the structure, with no special cases
for drums; existing songs open and save unchanged.

**Non-Goals:** a tree editor on the screen. The panel shows the structure, but it is made by playing and by three actions.

## Decisions

- **A subloop is a cell or a row, and a slot points at a subloop.** Sharing is then the structure itself: there is one copy of a
  repeated passage, so nothing has to be kept in step. The alternative, copies with a rule that edits look for matching notes,
  guesses what the player meant and fails as soon as two repeats drift apart.
- **Subloops belong to a track and are shared by its patterns.** A pattern is then another order of the same material, which is
  how a track is built up: the verse and the break use the same groove.
- **Structure changes by three actions, not by zooming.** Looking at a passage never changes the music. Repeat, Only here and
  Double are the only ways to make or break sharing, and each can be undone. Rows that exist spread changes by themselves.
- **"Lines up" is the one rule for cutting a cell**: the focus divides its surroundings evenly. A cut anywhere else would make
  slots of odd lengths that no later focus could reach by beats.
- **A time signature is beats, a beat length and groups**, for the whole project. Steps stay sixteenth notes, so every existing
  note keeps its place, and a bar of 7/8 is simply 14 steps. Groups are stored because 2+2+3 and 3+2+2 are different
  rhythms; they only steer the metronome, and later the accents of a new drum part. Changing it while stopped keeps every
  part's steps and only moves the bar lines.
- **A beat for the focus is the beat of the time signature**: a quarter note in 5/4, an eighth note in 7/8.
- **The focus is on the pattern, not on a track**, so a passage is tuned while hearing all its parts. Parts shorter than the
  focus repeat inside it, as they do in the whole pattern.
- **The focus is saved with the project** but, like the selected track, a change of it alone does not ask to save.
- **Eight levels and 64 bars are fixed limits**, with fixed pools of subloops and of 16-step blocks made when a project opens.
  Playback finds a step by walking down at most eight levels, so it stays free of allocation and its cost has a bound. When a
  pool is full, an action is refused with a message.
- **Shift is in scale steps and belongs to the slot.** The same cell can then be a bass figure under each chord. Semitones would
  leave the scale; a shift on the cell would not let two slots differ.
- **A shape is a kind of cell, and the chord belongs to the slot.** An arpeggiator, a chord sequence and a stab rhythm are then
  one thing. Held keys replace the slot's chord for as long as they are held, so the same shape is played live.
- **Colours for structure are not the note colours.** They only tell subloops apart, and they are used in the view of a row,
  where no notes are shown.
- **A project keeps its simple form where it can.** A part that is one unshared cell is written as steps in its pattern, so files
  from before are written back as they were, and small files stay readable.
- **Undo keeps the track's subloops as they were** before the last change, in place of one pattern. Go Back covers the whole
  project as before.

### How a project file looks

```yaml
time: 7/8
groups: [2, 2, 3]
tracks:
- track: 1
  kind: drums
  subloops:
  - name: groove
    steps: [...]            # a cell
  - name: fill
    steps: [...]
  - name: verse
    slots: [groove, groove, groove, fill]
- track: 2
  subloops:
  - name: riff
    shape: true
    steps: [...]            # chord steps
  - name: chords
    slots:
    - { play: riff, chord: [57, 60, 64] }
    - { play: riff, chord: [53, 57, 60] }
patterns:
- pattern: 1
  tracks:
  - { track: 1, part: verse }
  - { track: 2, part: chords }
```

Names are made by the app (a, b, c and so on) and can be changed in the file.

### Places on the DDJ-SX2

Added to the table of `add-groovebox-pads`. Not tried on the controller yet.

| Control | Use |
|---|---|
| Left jog wheel | start of the focus, by beats; with SHIFT by bars |
| Right jog wheel | end of the focus, by beats; with SHIFT by bars |
| SYNC, either side | widen the focus by one level; with SHIFT the whole pattern, or the last focus |
| GRID ADJUST, either side | Repeat |
| GRID SLIDE, either side | Only here |
| CENSOR, either side | Double |
| A slot's pad held, and the selector | shift of that slot |

How far a wheel turns for one beat is one constant, set by feel on the controller.

### Order of work

The pads, modes and the DDJ-SX2 of `add-groovebox-pads` come first, because every action here is used through them. Its Steps
mode is built on cells from the start if this change is accepted before that work begins.

## Risks / Trade-offs

- [The structure cannot be seen without a screen, so a change may reach further than the player thinks] → The pads show which
  slots share a subloop before a change is made, and Go Back undoes any change.
- [Deep nesting is hard to keep in mind] → Widening by one level and the outline on the panel show where the focus is. The limit
  of eight is far more than a player needs.
- [A change of the whole memory model can break playback and recording that work] → The first task moves the model with every
  existing test passing unchanged, before any new behaviour.
- [A wheel may give too coarse or too fine steps] → Measured in the first task of `add-groovebox-pads`; one constant.
- [A shape played through held keys changes pitch in the middle of a note] → A sounding note ends as written; the next takes the
  new chord.

## Migration Plan

Project files keep version 1. `time`, `groups`, `subloops`, `part` and `focus` are optional. A project that uses none of them is
written as before. An older app refuses a file that has them, naming the key.

## Open Questions

- Whether widening the focus should also happen when the wheels reach the edges of a slot. The owner judges it by hand.
