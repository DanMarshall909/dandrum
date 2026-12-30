---
name: dandrum-style-deep-house
description: Starting points for a deep house instrument or track in Dandrum - tempo, swing, drum programming, bass, chords and how the parts leave room for each other. Use with dandrum-make-a-sound and dandrum-make-a-groove when the musician names deep house or a neighbouring style.
---

# Deep house

A starting point. What the musician asks for wins over anything here.

What the style rests on: a steady kick with air around it, warm analogue-sounding synths, a simple idea with more
intricate layers on top in the same key, movement from filters instead of new notes, and parts placed left and right
so that the stereo picture is part of the tune. It must not be muddy.

## Time

- Tempo 118 to 124. Swing 54 to 58.
- Drums loop over 1 or 2 bars. Bass and chords run 2 to 8 bars, so use different track lengths.

## Parts

| Track | Sound | Pattern |
| --- | --- | --- |
| Drums | Kick: sine with a short pitch drop, long enough to feel, no click overload. Closed hat: short filtered noise. Open hat: longer noise. Clap or snare: noise burst with a little tone. | Kick on steps 1, 5, 9, 13. Open hat on 3, 7, 11, 15. Clap on 5 and 13. Closed hats on the sixteenths between with velocities that rise and fall, a few `late` by 0.05 to 0.15. A ghost snare at low velocity just before a clap. |
| Bass | One oscillator (saw or square) through a low-pass filter with a short envelope; no reverb. Notes 33 to 48. | Stays off the kick: play between the kicks, not on them. Two or three notes from the key. Lengths under one step, one longer note that slides into the next. |
| Chords | A pad or stab: several detuned saws, low-pass filter, slow-ish attack for a pad, fast decay for a stab. Minor sevenths and ninths. | Stabs off the beat (steps 3, 7, 11 or 4, 10). One chord held or two chords over four bars. |
| Lead or texture | Thin, high, a lot of echo. | Few notes, long gaps. Enters in a later pattern. |

## Room between the parts

- Kick and bass share the low end. Keep bass notes away from kick steps. Ducking one track under another is not
  possible yet, because each track is its own plugin.
- Cut the lows out of chords and hats with a high-pass filter.
- Keep kick and bass in the middle. Put hats, stabs and textures to the sides: a stereo patch can send a part to the
  left and its echo to the right.
- If the total peak is near 1.0, turn parts down. Do not add more.

## Movement

- Make filter cutoff the first control of the bass patch and of the chord patch, so it is knob 1 on each of those
  tracks. Write a pattern where step `knobs` open the filter over four bars, with a value on every step.
- Echo on the stabs, timed to three sixteenths: `3 * 60000 / tempo / 4` ms, worked out for the project's tempo.

## A build-up in patterns

1 kick and hats. 2 add bass. 3 add stabs. 4 everything, filter opening. 5 the drums drop out, chords and texture
only. 6 everything back.
