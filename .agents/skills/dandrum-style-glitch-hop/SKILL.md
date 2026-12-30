---
name: dandrum-style-glitch-hop
description: Starting points for a glitch-hop instrument, sequencer or track in Dandrum - half-time drums, stutters, off-grid timing, growling bass and cut-up fills. Use with dandrum-make-a-sound and dandrum-make-a-groove when the musician names glitch-hop or a neighbouring style.
---

# Glitch-hop

A starting point. What the musician asks for wins over anything here.

What the style rests on: a slow, heavy, swung hip-hop beat that keeps being interrupted. Stutters, repeats that
speed up, notes cut short, sudden silence, a bass that changes tone from note to note. The head-nod must survive the
interruptions: the kick and snare stay where the listener expects while everything else misbehaves.

## Time

- Tempo 85 to 110. Swing 58 to 66. Use 32-step (two-bar) drum patterns so that a fill can break the second bar.
- Feel comes from `late` (-0.49 to 0.5 of a step): snares a little late (0.1 to 0.25), some hats early, ghost notes
  well off the grid.

## Parts

| Track | Sound | Pattern |
| --- | --- | --- |
| Drums | Heavy kick with a long tail. Snare with a loud noise crack. Short hats. A rim or click. | At 85 to 110 the beat already feels half-time: kick on step 1 and around 11, snare on 5 and 13 of each bar. Leave holes. |
| Glitch | The same kit or a second one with very short decays; a noise burst; a pitched blip. | Stutters: the same hit on 2, 3 or 4 steps in a row with falling or rising velocity. Use `late` fractions to fit three or six hits into two steps. Notes with `length` 0.1 to 0.3. |
| Bass | Saw or square through a resonant low-pass filter with drive (`saturator`), or two detuned oscillators. | Long notes that are cut dead. Change the filter cutoff with step `knobs` so every note has a different tone: this is the "talking" bass. A step's knob value lasts for that step only, so write a value on every step. |
| Chords or melody | A short pluck or a detuned stab with echo. | Sparse. Chopped: play a chord, then repeat it as 3 or 4 very short notes. |

## Glitches to write with what exists

- Stutter: repeat one note on neighbouring steps. A step holds one note of each pitch, so for hits faster than
  the steps give each stuttering drum a second note in its kit (snare on 38 and 40, hat on 42 and 44) and put
  the twin on the same step with `late: 0.5`.
- Triplet burst: three even hits across two steps are step N on the grid, then on step N+1 one note with
  `late: -0.33` and its twin with `late: 0.33`.
- Speed-up roll: gaps of 2 steps, then 1, then halves using the twin note.
- Cut: a note with a tiny `length` where a long one is expected, followed by empty steps.
- Tone jump: step `knobs` moving cutoff or drive sharply between neighbouring steps.
- Drop-out: one pattern where a bar has only the bass, or nothing for four steps before the snare.
- Tracks of odd length (a 12-step glitch track against 32-step drums) so the interruptions never line up twice.

## A sequencer, not only a track

If the musician asks for a glitch-hop *sequencer*, they want to perform the interruptions. Today that means
patterns they switch between: a plain groove, then variations of it with more and more glitch, then a breakdown.
Live stutter, repeat and reverse controls cannot be built yet. Say so and record the request.

## Room between the parts

Kick and bass share the low end, so keep bass notes off the kick steps or duck the bass. Leave real silence: the
gaps are part of the rhythm.
