## Decisions

- **Four equal capacitors.** The circuit halves one. That changed the fit by less than 0.1 dB in every set tried.
- **`cutoff` is where the filter rings**, as with the Moog ladder, so key tracking stays in tune. A diode ladder is 25 dB down
  there without resonance, against 12 dB for a Moog, so the same `cutoff` sounds darker.
- **The input rises with resonance by `sqrt(1 + feedback)`.** Across sets A2, B2 and C2 the recorded level fell by 43 to
  68 % of the decibels that the feedback takes, counted from the first note of each set, at about 0.1. Below that the rule
  is a guess. D2 and E2, with a strong envelope and accent, do not follow this.
- **No low cut in the feedback.** The real circuit couples it through capacitors, but cuts from 30 to 250 Hz all fitted worse.
- **One saturation, at the input.** The circuit saturates in every stage. The recordings do not isolate that, so it waits
  for evidence.
- **`adjustments` are refused** until they can be solved together with stages that load each other.

## Limits

- Fitted to the harmonics of unaccented saw notes only. Accent, square, slide and distortion are not covered.
- It self-oscillates at full resonance. A stock TB-303 is reported not to; keep `resonance` at 0.9 or less for one.
