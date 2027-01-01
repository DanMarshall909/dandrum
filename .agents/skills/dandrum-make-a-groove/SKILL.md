---
name: dandrum-make-a-groove
description: Put Dandrum sounds into tracks, patterns and steps as a groovebox project file that the musician opens and plays. Use when asked for a beat, a loop, a sequence, a track or a playable demo.
---

# Make a groove

A groovebox project is one YAML file: 8 tracks, 16 patterns, and up to 64 steps per track in each pattern. A step is
a sixteenth note, so 16 steps are one bar of 4/4. Numbers count from 1. Anything left out has its default.

```yaml
groovebox: 1
tempo: 122
swing: 56            # 50 is straight; higher makes every second step late
tracks:
- track: 1
  volume: 0.8
  knobs:
  - { knob: 1, value: 60 }           # 0 to 127
  plugins:
  - name: Dandrum Patch Player
    format: VST3
    file: /home/me/.vst3/Dandrum Patch Player.vst3
  assignments:
  - { knob: 1, plugin: 1, parameter: '1020825335' }
patterns:
- pattern: 1
  tracks:
  - track: 1
    length: 32                        # steps, 16 if left out; tracks may differ in length and loop on their own
    steps:
    - step: 1
      notes:
      - { note: 36, velocity: 110 }
    - step: 4
      notes:
      - { note: 36, velocity: 70, length: 0.5, late: 0.2 }
      knobs: { 1: 110 }               # a knob value held on this step
```

- `length` on a note is in steps and may be a fraction. A note longer than the gap to the next one overlaps it.
- `late` moves one note off the grid, in steps, from -0.49 to 0.5. Negative is early. This is how a groove gets
  its feel. For a note further off than that, put it on the neighbouring step.
- Several notes on one step make a chord, up to 8. They must differ in pitch: a step holds one note of each pitch.
- `swing` runs from 50 to 75 and delays every second sixteenth by (swing - 50) / 50 of a step. It cannot swing eighth notes: use `late` for that.
- `volume` is a plain multiplier from 0 to 1 and defaults to 1.
- Velocity is 1 to 127 and defaults to 100. Tempo is 20 to 300.
- A knob value of 0 to 127 moves its control from `min` to `max`. Values under a track's `knobs` are sent when the
  project opens, so set each to match the patch's default or the sound will change. Leaving `knobs` and
  `assignments` out is fine: the patch then plays at its defaults.
- A pattern is at most 64 steps (4 bars). Split a longer form, such as a 12-bar blues, over several patterns. A
  pattern chosen while playing starts when the current one ends, so the musician steps through them.
- To play the patterns from beginning to end, write the song at the top level: `play_arrangement: true` and
  `arrangement: [{ pattern: 1, repeats: 2 }, { pattern: 4 }]`. Up to 64 sections, `repeats` 1 to 64 and 1 if left
  out. PLAY then goes through it and stops; a pattern the musician chooses while it plays takes over.
- A step's `knobs` are how a filter moves across a pattern. A value lasts for its step only; the next step without
  one returns to the track's knob value. To hold a tone, write it on every step.
- Unknown keys are refused when the file is opened, with a message. Nothing checks a project file before the app
  opens it, so have your script assert the limits above.
- `file` must be the full path to the plugin on the musician's machine. An effect is a second plugin on the same
  track: `Dandrum Patch Player FX`.
- Patch Player's host knobs have parameter ids `1020825335` to `1020825366`, one per knob, in order. The patch's
  root `control` inputs take those knobs in the order they are declared.

## Lay out the tracks

Give each part its own track: drums on one (a kit patch, one note per drum), then bass, chords, lead. Different
pattern lengths per track are welcome: a two-bar drum loop under a four-bar bassline.

Write patterns as a build-up, so the musician can move through them: pattern 1 the groove alone, later patterns
adding and taking away parts. Say in a comment at the top of the file what each pattern is. Comments are lost when
the app saves the file, so repeat that list in a `README.md` beside it.

## Generate, don't type

Write a small script in the musician's folder that prints the project file, and keep it there. A hand-typed
64-step pattern hides mistakes; a script shows the idea (the riff, the velocities, the timing) in a few lines.

## The manual step

A project cannot name a patch file yet. Write `patches.yaml` beside the project:

```yaml
- { track: 1, plugin: 1, patch: drums.yaml }
- { track: 2, plugin: 1, patch: bass.yaml }
```

The app remembers the patch by writing a `state` file for the plugin into a folder beside the project.

Then tell the musician: open the project in `./demo groovebox`, and for each line open that plugin's window, choose
**Open** and pick the patch. After they save the project, it remembers. Record this in `REQUESTS.md` as a missing
tool.

## Check it

- Render every patch with the notes its track really plays, using the fixture in `dandrum-make-a-sound`.
- Check each note is one its patch answers to. A drum track that sends a note no `event_filter` picks is silent.
- Add up the peaks of the parts that play together and keep the total under 1.0 by lowering track `volume`. This
  is the worst case; peaks seldom coincide, so do not go far below it.
- The fixture knows nothing of steps, swing, `late` or knobs. Your script must turn steps into frames, keep every
  event (the last note-off too) inside `length_frames`, and render a knob-driven part at several fixed knob values.
- No tool renders the whole project. Say so, and ask the musician to listen.

## Open it

`./demo groovebox /full/path/to/project.yaml` opens it directly, or use File, Open in the app. Space plays and stops.
