---
name: dandrum-style-jazz
description: Starting points for a jazz instrument or track in Dandrum - swing feel, jazz drumming on ride, hi-hat, snare and kick, walking bass, chord voicings and comping. Use with dandrum-make-a-sound and dandrum-make-a-groove when the musician names jazz, swing, bebop or a jazz trio.
---

# Jazz

A starting point. What the musician asks for wins over anything here.

What the style rests on: the time is carried by the ride cymbal and the walking bass, not by the kick. Everything
else converses around them. Nothing repeats exactly, loud and soft vary all the time, and the drums are played
lightly.

## Time

- Tempo 110 to 180 for medium swing. A step is a sixteenth, so a beat is 4 steps and a bar is 16.
- Swing eighths are a triplet feel: the off-beat eighth falls two thirds of the way through the beat. A beat is 4
  steps, so write the off-beat on the beat's fourth step with `late: -0.33` (steps 4, 8, 12 and 16 of a bar). At
  faster tempos move it earlier, towards `late: -0.49`. Leave the project `swing` at 50: it moves sixteenths, not
  eighths.
- Triplets, for fills: the thirds of a beat are its first step, its second step with `late: 0.33`, and its fourth
  step with `late: -0.33`.
- Write 64-step patterns (4 bars), and several of them. Short loops sound mechanical in this style. A 12-bar blues
  is three patterns that the musician steps through.

## Jazz drumming

One kit patch, General MIDI notes: kick 36, snare 38, closed (pedal) hi-hat 42, ride 51. Add a cross-stick (37) or
brushes if asked. Every drum must answer to velocity, because this style lives on loud and soft.

| Drum | Sound | Pattern |
| --- | --- | --- |
| Ride 51 | Plain noise is only a hiss. Use about five square oscillators at unrelated pitches between 1.5 and 5.5 kHz, high-pass near 1.5 kHz, low-pass near 6.5 kHz, a little noise, a decay of two to three seconds and a short louder ping at the start. Several voices so tails overlap. Not loud. | The ride pattern: beat 1; beat 2 and its swung off-beat; beat 3; beat 4 and its swung off-beat. In steps: 1, 5, 8 (late -0.33), 9, 13, 16 (late -0.33). Accent beats 2 and 4 slightly; vary every velocity. |
| Hi-hat 42 | Very short, closed "chick". | Beats 2 and 4: steps 5 and 13. Every bar. |
| Kick 36 | Soft, round, short. | "Feathered": every beat at very low velocity (20 to 35), or left out. Now and then one louder "bomb" on an off-beat. |
| Snare 38 | Light, with snare-wire noise. | Comping: low-velocity notes on swung off-beats, different in each bar, never on every one. Ghost notes at velocity 15 to 30. A short fill at the end of a 4 or 8 bar phrase. |

Drummers push and pull: move ride notes a hair late or early (`late` of ±0.05) so no two bars match.

## Walking bass

- A plucked, round sound: sine or triangle with a fast attack and a decay of a few hundred milliseconds, a little
  filter. Low register (notes 28 to 55).
- One note on every beat (steps 1, 5, 9, 13), length close to 4 steps.
- Beat 1 is the root of the chord. The other beats walk through chord and scale notes, and beat 4 approaches the
  next root from a semitone above or below.
- Add an occasional swung pickup note before a beat.

## Chords and comping

- Piano or electric-piano sound: sine or triangle plus a quieter octave, fast attack, medium decay. Polyphonic: see
  `examples/patches/polyphonic-chords.yaml`.
- Voicings without the root, since the bass plays it: thirds and sevenths with a ninth or thirteenth. For Dm7 play
  F A C E; for G7 play F A B E; for Cmaj7 play E G B D.
- Progressions: ii-V-I (Dm7, G7, Cmaj7), or a 12-bar blues in F or B flat.
- Comp sparsely on swung off-beats, short and medium notes, a different rhythm in each bar. Leave bars empty.

## A melody

Optional. A simple line from the chord notes with swung eighths, in a later pattern. Leave space after each phrase.

## Levels

Ride and bass carry the tune, so they are the reference. Kick well below the bass. Nothing should be as loud as a
dance-music kick.

## A set of patterns

1 ride, hi-hat and bass over the progression. 2 add piano comping. 3 add snare comping and kick bombs. 4 a melody
chorus. 5 a chorus with a drum fill at the end. 6 bass and ride only.
