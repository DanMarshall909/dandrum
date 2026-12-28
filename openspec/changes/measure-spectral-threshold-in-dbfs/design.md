## Decisions

1. **Reference level.** A sine of amplitude A centred on a bin has magnitude A × (sum of the window) / 2 there, because
   half its energy is at the mirrored negative frequency. The Hann window sums to N / 2, so full scale is N / 4. The
   constant (0 Hz) and Nyquist bins have no mirror, so their full scale is N / 2. This is the usual amplitude spectrum.
2. **Scale the threshold, not the bins.** The linear threshold is multiplied by the reference level of each bin. The
   bins, and so the resynthesis, are untouched. The review measured 2 to 4 ns more per sample at 2048 frames.
3. **Peak level, not RMS.** A full-scale sine reads 0 dB, as on a peak meter, rather than -3 dB.

## Consequences

- A sine between two bins reads up to 1.4 dB low, a property of the Hann window.
- Noise spreads over all bins, so its level per bin still falls as the frame size grows. That is true of every spectral
  gate.

- At an odd frame size the top bin is next to its own mirror, which leaks into it: a sine there reads 1 to 3.5 dB high.
  Odd sizes already did not resynthesise correctly, because the hop is half a frame rounded down.

## Not in this change

- Rejecting odd frame sizes; recorded on #62.
- The dry signal of `mix` is not delayed to match the processed signal; recorded on #62.
