## Why

The owner wants to play the groovebox from muscle memory: what is great about an MPC, without menus, programs or a Song
mode. Today it is worked with a mouse, and every pad, button and key of a MIDI controller plays the one selected track.

## What Changes

- Two modes for playing, **Drums** and **Synth**. The 16 pads play drum sounds in one and notes of a scale in the other.
- The Pioneer DDJ-SX2 is recognised and works without set-up: pads that respond to strength, knobs, transport and lights.
- **Steps**, a third mode for drums: the pads are the 16 steps of one drum sound and light up where it plays, as on a TR-909.
  A touch strip and a jog wheel move through longer loops, and the wheel plays the steps it passes.
- **Each note has a colour**, chosen so that notes that fit together look alike. It shows how notes relate without any theory.
- A MIDI keyboard always plays the synth while the pads play drums, so both hands have their own instrument.
- The four faders of the DDJ-SX2 are the volumes of tracks 1 to 4, and LOAD above each puts another instrument on its track:
  a plugin, or a Dandrum patch without opening the Patch Player first.
- Note Repeat and Erase, for as long as a button is held.
- Capture keeps what was just played without recording.
- Keep and Go Back: mark a good moment, try anything, and return to it.
- Each track is a drum track or a synth track. Existing projects open with synth tracks.
- A drum kit patch for the Patch Player, so that the pads have sounds.

## Capabilities

### New Capabilities

- `groovebox-control-surface`: modes, pads, held buttons, Capture, Keep and Go Back, and the DDJ-SX2.

### Modified Capabilities

- `groovebox`: keys can go to a track that is not the selected one, project files say what kind each track is, and the
  step buttons of a drum track show one drum sound.

## Impact

- `src/groovebox-core/`: sources of input, track kinds, Note Repeat, Erase, Capture, snapshots, project format.
- `src/groovebox/`: telling MIDI devices apart, the DDJ-SX2, its lights, the mode and new buttons on the panel.
- A new example patch, README, `scripts/demos.json` only if the demo's description changes.
- Not included: chopping samples, A/B morph on the crossfader, other uses of the jog wheels, EQ and filter on the channel strips,
  faders for tracks 5 to 8, 16 Levels, Mutate, a song strip,
  knobs for each drum sound, and other pad controllers.
