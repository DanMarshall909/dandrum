## Context

`CombFilter` holds a fixed-length line sized for the lowest cutoff and moves a read tap. The tap was a whole number of
samples. The filter's `cutoff` input is a single-precision control read per sample through the shared 20 Hz–8 kHz curve.

## Decisions

1. **Third-order Lagrange interpolation, four points centred on the delay.** Linear interpolation is a low-pass whose
   strength depends on the fractional part, so in the feedback loop a comb's brightness would change from note to
   note. An all-pass interpolator has a flat response but rings when the delay is modulated, and `cutoff` is modulated
   per sample. Lagrange needs no state, so modulation is clean, and with the delay between its two middle points its
   gain is at most 1 at every frequency (checked numerically over 201 fractions × 2001 frequencies: maximum
   1.0000000000000002), so a feedback comb at the maximum gain of 0.99 stays bounded.
2. **Linear interpolation under two samples.** The nearest of the four points is one sample nearer than the whole part
   of the delay; a feedback comb cannot read a sample newer than one frame old. Delays under two samples are reachable
   only below a 16 kHz sample rate. Linear interpolation also never exceeds unity gain.
3. **A whole-sample delay stays exact.** At a fractional part of zero the Lagrange weights are exactly 0, 1, 0, 0, so
   the existing exact scenarios hold without a special case.
4. **The line holds two samples more than the longest delay**, for the two points further back than the delay.
5. **Not-a-number delay requests become the shortest delay.** `f64::clamp` passes NaN through; `max` then `min` does
   not. The cutoff path already maps a NaN control to 20 Hz, so this protects only direct `set_delay` callers.

## Consequences

- A cutoff control cannot name most whole-sample delays exactly in single precision; the delay lands within about
  2e-5 samples of them and neighbouring frames carry that much of an impulse. Two graph-level tests that relied on
  rounding now state a tolerance or use closer control values.
- Four line reads per sample instead of one. No allocation; the realtime-safety test covers the comb.
- Lagrange interpolation attenuates high frequencies at fractional delays. The worst case is a half-sample fraction:
  about −1.1 dB per pass at a quarter of the sample rate, −5.3 dB at three eighths, and a null at Nyquist. High
  harmonics therefore decay faster than at whole-sample delays. Linear interpolation would lose −3 dB per pass at a
  quarter of the sample rate in the same case.

## Not in this change

- Convolution spreading its per-block work across callbacks (#62).
- Retitling the `modulation-semantics` scenario "A non-finite value is not clamped" (a #62 review nit). OpenSpec
  validation treats a retitled scenario in a MODIFIED requirement as a dropped one, so it needs its own decision.
- Whether the shared cutoff curve should clamp above control 1.0 or extend past 8 kHz: every algorithm already limits
  itself to Nyquist, so this is a product decision about range, raised with the owner.
