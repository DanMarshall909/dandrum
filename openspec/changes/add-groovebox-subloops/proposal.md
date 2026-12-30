## Why

The owner wants to build a track by playing, as on a guitar: parts of different lengths, a passage to zoom into and refine,
and the refinement heard everywhere that passage repeats. Today a part is one flat list of at most 64 steps in 4/4, so a
repeated bar is four copies, and fixing one fixes only one.

## What Changes

- A part is made of **subloops**. A subloop is a cell of notes, or a row of slots that each play a subloop. Rows nest, and a
  subloop can be used in many places, so a change to it is heard in all of them.
- A **focus**: a passage that starts and ends on a beat and loops by itself while it is refined. Two dials set its start and
  its end; on the DDJ-SX2 these are the left and right wheels.
- Three actions change the structure by hand: **Repeat** makes the focused passage fill its surroundings, **Only here** makes
  one repeat different, and **Double** makes a part twice as long.
- On synth tracks a slot can play its subloop **shifted** along the scale, or play a **shape** through a chord. Holding a chord
  on the keyboard plays the shape through those notes, which is an arpeggiator.
- The pads show the structure: slots that play the same subloop have the same colour.
- Parts can be up to 64 bars long.
- A project has a **time signature**: 1 to 16 beats in a bar, of quarter or eighth notes, so 3/4, 5/4, 6/8, 7/8 and 12/8 all work.
  Eighth-note beats are grouped, as in 2+2+3, and the metronome follows the groups.
- Project files list each subloop once. Files from before open and save as they were.

## Capabilities

### New Capabilities

- `groovebox-subloops`: parts made of subloops, the focus, the actions that change structure, shifts and shapes, and how
  they are saved.

### Modified Capabilities

- `groovebox`: a track's part can be 64 bars long instead of 64 steps, and bars follow a time signature that is no longer always 4/4.

## Impact

- `src/groovebox-core/`: how patterns are held in memory, playback, recording, undo and the project format.
- `src/groovebox/`: the panel's view of a part, the focus, and the new controls.
- `add-groovebox-pads` loses its step cursor on the jog wheel, because the wheels set the focus.
- Not included: a time signature for each part or a change of it inside a pattern, tempo changes inside a pattern,
  and a piano roll.
