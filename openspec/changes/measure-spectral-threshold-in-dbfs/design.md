## Decisions

1. **Reference level.** A sine of amplitude A centred on a bin has magnitude A × (sum of the window) / 2 there, because
   half its energy is at the mirrored negative frequency. The Hann window sums to N / 2, so full scale is N / 4. The
   constant (0 Hz) and Nyquist bins have no mirror, so their full scale is N / 2. This is the usual amplitude spectrum.
2. **Scale the threshold, not the bins.** Each frame multiplies the linear threshold by the reference level once. The
   bins, and so the resynthesis, are untouched, and a bin costs the same as before.
3. **Peak level, not RMS.** A full-scale sine reads 0 dB, as on a peak meter, rather than -3 dB.

## Consequences

- A sine between two bins reads up to 1.4 dB low, a property of the Hann window.
- Noise spreads over all bins, so its level per bin still falls as the frame size grows. That is true of every spectral
  gate.

## Not in this change

- The dry signal of `mix` is not delayed to match the processed signal; recorded on #62.
