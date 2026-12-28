## Context

`CombFilter` holds a fixed-length line sized for the lowest cutoff and moves a read tap. The tap was a whole number of
samples. The filter's `cutoff` input is a single-precision control read per sample through the shared 20 Hz–8 kHz curve.

## Decisions

1. **Linear interpolation between the two samples either side of the delay.** Its weights are never negative and sum
   to one, so every read is a weighted average of held samples. A feedback comb at gain g therefore holds at most
   1 / (1 − g) per unit of input however the delay moves, the same bound the whole-sample comb had. `cutoff` is read
   per sample with no smoothing, so the bound has to hold under audio-rate modulation.
2. **Third-order Lagrange interpolation was tried and rejected.** It is flatter (39.5 dB at the peak of the 3 kHz
   example against 30.6 dB for linear) and never exceeds unity gain at a fixed delay, but its weights have an absolute
   sum of up to 1.25. With the delay moving every sample the loop gain can exceed one: the independent review made the
   comb grow without limit at resonance 0.9 and above (for example `cutoff` alternating 0.85 / 0.87 at resonance 1.0).
   An all-pass interpolator has the same class of problem and rings when modulated.
3. **A whole-sample delay stays exact.** At a fractional part of zero the weights are exactly 1 and 0.
4. **The line holds one sample more than the longest delay**, for the older of the two samples read.
5. **Not-a-number delay requests become the shortest delay.** `f64::clamp` passes NaN through; `max` then `min` does
   not. The cutoff path already maps a NaN control to 20 Hz, so this protects only direct `set_delay` callers.

## Consequences

- A cutoff control cannot name most whole-sample delays exactly in single precision; the delay lands within about
  2e-5 samples of them and neighbouring frames carry that much of an impulse. Two graph-level tests that relied on
  rounding now state a tolerance or use closer control values.
- Two line reads per sample instead of one. No allocation; the realtime-safety test covers the comb.
- Linear interpolation is a low-pass whose strength depends on the fractional part of the delay: none at a whole
  sample, and at a half sample −3 dB per pass at a quarter of the sample rate with a null at Nyquist. A comb between
  whole samples therefore resonates less sharply and decays faster in its upper harmonics than one on a whole sample
  (30.6 dB against 40 dB at the peak in the 3 kHz example). It is in tune, which the rounded delay was not. A flatter
  interpolator that keeps the bound under modulation is a possible later improvement and is raised with the owner.

## Not in this change

- Convolution spreading its per-block work across callbacks (#62).
- Retitling the `modulation-semantics` scenario "A non-finite value is not clamped" (a #62 review nit). OpenSpec
  validation treats a retitled scenario in a MODIFIED requirement as a dropped one, so it needs its own decision.
- Whether the shared cutoff curve should clamp above control 1.0 or extend past 8 kHz: every algorithm already limits
  itself to Nyquist, so this is a product decision about range, raised with the owner.
