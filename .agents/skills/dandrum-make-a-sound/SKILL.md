---
name: dandrum-make-a-sound
description: Make or change a Dandrum sound - a synth, a bass, a drum kit or an effect - as a YAML patch, hear it with your own notes, and check it. Use whenever a musician asks for a sound, a tone change, or a drum kit.
---

# Make a sound

A sound is a patch: one YAML file. `ports` are what the outside sees, `modules` are the parts, `connections` are
cables. Read "Patch authoring and offline rendering" in `README.md` first; it is short.

## Start from the nearest example

Copy one into the musician's folder and change it. Do not write a patch from nothing.

| Wanted | Start from |
| --- | --- |
| Synth with a filter, knobs ready | `src/patch-player/starters/starter-synth.yaml` |
| Effect | `src/patch-player/starters/starter-effect.yaml` |
| Chords, pads | `examples/patches/polyphonic-pad.yaml`, `polyphonic-chords.yaml` |
| Acid bass | `examples/patches/tb303.yaml` and `docs/tb303.md` |
| Drum kit, one note per drum, louder when hit harder | `examples/patches/drum-kit.yaml` |
| Kick, snare, hats made from oscillators and noise | `examples/patches/synthetic-808-kick.yaml` and `docs/drum-voice-authoring.md` |
| Samples | `examples/patches/minimal-sampler.yaml`, `advanced-drum-kit.yaml` |
| Echo, reverb | `examples/patches/echo-demo.yaml`, `reverb-demo.yaml` |
| A knob that moves several things | `examples/patches/modulation-base-and-depth.yaml` |

There is no single page listing every module and its ports. Each module's ports, static arguments, defaults and
ranges are declared in `src/rust-engine/src/kernel/builtins.rs`; read the entry for a module before using it, and
search the examples for it in use. Behaviour is specified in `openspec/specs/built-in-modules/spec.md` and the specs
beside it.

Facts that are easy to get wrong:

- Velocity does nothing unless you wire it. Inside a `poly` voice, multiply the level by `voice.velocity` (0 to 1,
  linear) with a `control_multiply` (`base`, `factor`, `value`), as `drum-kit.yaml` does. Otherwise every note
  plays at full level.
- Filter `cutoff` runs 0 to 1 over 20 Hz to 20 kHz on a logarithmic scale; 0.43 is about 400 Hz.
- Filter algorithms are `biquad`, `moog` and `diode_ladder`. Modes are `lowpass`, `highpass` and `peaking`. There is no band-pass: use a high-pass into a low-pass.
- Oscillator `pitch` is a ratio of 220 Hz, and `voice.note` or `note_to_rate` feeds it directly.
- `adsr` follows the note's gate. `decay` is a one-shot that ignores note-off, and its `time_ms` is roughly the time
  to silence.
- ADSR times are milliseconds.
- A biquad filter at `resonance: 0` has a very shallow slope and loses level. Start near 0.2.
- The `moog` filter is a low-pass. For a high-pass use `biquad`.
- A `slew` starts at 0, so a smoothed cutoff makes the first note after loading dark.
- Inside a `poly` voice an `audio_mixer` may only be the last module. Three detuned oscillators through one filter
  need care: see `docs/drum-voice-authoring.md`, and render to confirm.
- Echo and reverb inputs are normalised 0 to 1 even where the name ends in `_ms`; read the module's entry.
- There is no pan block. To place a part to one side, use an `echo` with `dry: 0, wet: 1, feedback: 0` and
  different left and right times. The shortest echo time is 1 ms, not 0.

## Rules that save time

- Give every patch a `master` output. In a studio it may be mono. Elsewhere give it `channels: 2`: the groovebox and the fixture below expect it. Some
  examples are mono: give each audio module `static: { channels: 2 }`.
- A `poly`'s `notes` input takes one cable, so each drum note needs its own `event_filter` and `poly`.
- Notes arrive through a `midi_input` module, or through a root `event` input port. A root port maps to one place,
  so a kit that needs several `event_filter`s must use `midi_input`.
- A drum kit is one patch: an `event_filter` per drum picks its note and feeds a `poly` holding that drum's voice.
  Use the General MIDI notes (kick 36, snare 38, closed hat 42, open hat 46, ride 51) unless the musician wants
  others. Give a long cymbal several voices so that its tails overlap.
- Each root `control` input becomes a knob. Give it `default`, `min` and `max`. Order matters: the first eight become
  the groovebox's knobs 1 to 8.
- A cable into a control replaces its default. To add modulation to a base value, combine them with a module, as
  `modulation-base-and-depth.yaml` does.
- Leave headroom: several tracks will be added together.
- A control with `min` and `max` moves linearly between them, except that a positive range spanning a factor of 100
  or more moves logarithmically.
- Name things with domain terms: `cutoff`, `decay_ms`, `gain`.

## Hear it with your own notes

Write a fixture. Frames are samples: a sixteenth-note step is `48000 * 60 / tempo / 4` frames, 6000 at 120 BPM. The
only events are `note_on` and `note_off`; a fixture cannot move a knob. Event frames
count from the start of the loop, cannot be negative, and repeat with `repetitions`.

```yaml
version: 1
name: bass check
patch: bass.yaml            # relative to this file
render: { sample_rate_hz: 48000, block_size_frames: 64, duration_frames: 192000 }
analysis: { frame_size: 1024, hop_size: 128, min_frequency_hz: 30, max_frequency_hz: 20000, silence_rms: 0.00001 }
timeline:
  tempo_bpm: 120
  steps_per_bar: 16
  start_frame: 0
  length_frames: 96000      # one bar
  repetitions: 2
  events:
    - { frame: 0, type: note_on, note: 36, velocity: 100 }
    - { frame: 5000, type: note_off, note: 36 }
```

```bash
build/rust-products/debug/dandrum-sound-workbench render bass-check.yaml \
  --output-wav bass-check.wav --output-metrics bass-check.csv
```

## Check it

You cannot listen, so read the numbers. The CSV has `rms`, `peak` and `spectral_centroid_hz` every 128 frames, for
left and right added together. To check stereo placement, read the left and right channels of the WAV yourself.

- A mistake in the patch stops the render with a message that names the rule. Fix that first. Some mistakes give
  silence with no message: an audio input left unconnected, or a definition port whose `default` you expected to
  apply. Render each new voice alone before building on it.
- `peak` must stay below 1.0, and should sit near 0.5 or lower for one part of a mix.
- `rms` must rise on each note and fall between notes. Flat silence means no cable reaches `master`, or the notes do
  not reach the voice.
- `spectral_centroid_hz` says how bright it is: a bass should be low and a hat high. A filter sweep shows as the
  centroid moving.
- Silent frames have an empty `spectral_centroid_hz` cell. Quote a fixture `name` that contains a colon.
- Rough targets for the median centroid: kick near 80 Hz, bass 100 to 300 Hz, snare 2 to 7 kHz, ride near 6 kHz,
  closed hat near 9 kHz.
- Change one thing, render again, and compare.
- The debug build renders at about real time. Keep fixtures to a few bars, and write a script that renders them
  all and prints one line of peak, rms and centroid for each.

Say to the musician what you checked and that you have not heard it. Their ears are the final test.

## Let the musician play it

`./demo patch-player`, then **Open** and choose the patch. Every save reloads it, a mistake is shown on screen and
the last good version plays on. The musician can turn knobs while you edit.

## Limits

A script module plays live, but only notes that reach it through a `midi_input` module pass through it
(`docs/script-modules.md`). A patch cannot send notes to another, and feedback needs a `feedback_delay`.
If a sound needs a module that does not exist, follow "When Dandrum cannot do it" in `dandrum-instrument`.
