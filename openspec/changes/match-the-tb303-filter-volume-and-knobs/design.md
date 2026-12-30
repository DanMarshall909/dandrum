## Evidence

- **Filter:** seven circuit structures were fitted to 700 moments of the 100 plain saw notes, with the cutoff free at each
  moment. The old one, a gain of the square root of the feedback and one low cut, was 0.80 dB off in tone and 0.55 dB in
  loudness. The schematic's structure, with its corners and mix free, was 0.69 and 0.40 dB off.
- **What the schematic shows:** the amplifier hears the filter's output through 220k and the wiper of the resonance knob
  through 100k. So resonance adds up to 2.2 times the output. The fit says 2.08.
- **Simplest form that keeps the gain:** one low cut of 43 Hz in the feedback, one of about 145 Hz after the filter, and the
  added gain: 0.70 and 0.56 dB. The capacitors' own corners in the loop add up to 34 Hz.
- **Knobs:** with that filter the cutoff of each moment can be read from the recordings. One exponential envelope with a
  start, an end and a time for each knob position follows all plain notes within 0.07 octave. The tables show one shape of
  travel for resonance and accent, and one for envelope modulation and decay.
- **Accent loudness:** the boost is the same whatever the other knobs do: 0, 1.3, 3.3 and about 5 dB at a quarter, half,
  three quarters and full.
- **Over all 400 notes** tone goes from 1.45 to 0.88 dB and loudness from 1.57 to 0.92 dB.

## Decisions

- **Knobs by position.** A plugin's knob usually shows its own unit. Here the hardware has none, and settings written for it
  can be copied. The curves are a bend and one or two S-curves of `curve_mapper`.
- **The threshold is a `curve_mapper`,** not a new module.
- **The accent's depth stays at the schematic's ratio** to envelope modulation (1.1 against 0.5). A free fit is no better.
- **`drift` is a primitive.** Nothing else gives a slow random control. It needs state for each voice, any instrument can use
  it, and its behaviour is easy to test. At a rate of 0 it also gives the fixed offsets of a unit.
- **Imperfections start at 0,** so the patch plays the machine that was measured. How far they go at 1 was chosen, not
  measured: a quarter semitone and a fifth of an octave for drift, a fifth of a semitone and half an octave for a unit.
- **The hiss goes into the filter,** so it ends with the note. The original always hisses, which few would want in a DAW.
- **Cost:** about 1 to 1.5 % of a core more than before, at 48 kHz on the development machine.

## Limits

- `variation` can ask for a decay of 5.3 s, but the envelope stops at 5 s. At full `decay` and `variation` the three slowest
  units are about 6 % short.
- With all imperfections at 1, a few of the loudest settings peak just over full scale. The highest found was 1.06.
- The filter's saturation is not fitted. Below about 1 kHz the low cut in the loop keeps full resonance from sustaining
  itself, which the TB-303 does not do either.
- At full resonance the lowest three harmonics are about 1.5 dB too loud.
- The recordings hold one note, so nothing here checks other pitches, slides or accents in a row.
