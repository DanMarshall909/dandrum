## Evidence

- **Square:** dividing the recorded square by the recorded saw, harmonic by harmonic, removes the filter. A full simulation
  of the shaper (Q8 and its parts, from the service schematic) matches the result within 0.7 % once the saw's voltages and
  the transistor's gain are fitted. The cheaper model in the engine gets 0.6 %, loudness included.
- **Pitch:** four sets of voltages fit the low C about equally well. They agree on the pulse width at other pitches within
  2 % of a cycle, so the prediction does not hang on the choice.
- **Accent:** in the recordings an accented note darkens faster the higher the resonance, as the circuit says. Of 35 pairs
  of depth and threshold the best on the first 130 ms was 1.2 and 0.5. The resistors (220k and 100k) and the fitted envelope
  modulation give 1.17. Several other pairs come close, so the depth rests on the schematic and the threshold on the fit.
- **Over all 400 notes** tone goes from 1.57 to 1.45 dB and loudness from 1.54 to 1.57 dB.

## Decisions

- **Two waveforms of `oscillator`, not a new module.** They need its pitch, phase and note handling. The names say what they
  are, not the product, as `docs/nomenclature.md` asks.
- **`accent_sweep` is a primitive.** Its diode charges the capacitor by one path and lets it empty by another, which cables
  cannot express. It needs state for each voice and has clear, testable behaviour.
- **Twice the sample rate, with sudden changes spread over two steps,** keeps both waves clean. The transistor switches on
  almost as fast as the saw jumps, so the square follows it in 16 finer parts, only while it switches. Below 10 kHz,
  what folds back down is at least 66 dB under notes up to 2.1 kHz, at 44.1 to 96 kHz. From 10 to 20 kHz it is at least
  54 dB under them. The first version rounded only the jump, and reached
  -38 dB. The plain `saw` stays as it is, so no patch changes.
- **Cost:** the whole patch takes about 4 % of one core for a low C at 48 kHz on the development machine, against 2.4 % before. The
  transistor switches more slowly on lower notes, so an octave down it takes 6 to 7 %.
- **The oscillators run on between notes**, as on the original.
- **`accent` starts at 0.8**, three quarters of the way on the hardware. At 0.6 an accent hardly passes the threshold.

## Limits

- No recording checks the climb, or any pitch but the low C.
- The saw is an ideal ramp. The recordings show no curve, but the filter would hide a slight one.
- The accent's loudness still uses the earlier fitted curve, not its circuit.
