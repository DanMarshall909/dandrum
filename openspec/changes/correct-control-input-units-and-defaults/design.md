## Context

The modulation-semantics work (#8) gave every ranged built-in control input a unit and a destination clamp, and
parked three disagreements on two named exemption lists pending #62. This change resolves them, plus the saturator's
missing defaults, under the guiding principle: behave as a plugin developer expects.

## Goals / Non-Goals

**Goals:** a parameter value can never leave its declared range; declared units are the units the DSP reads; an
unconnected module is neutral.

**Non-Goals:** widening any declared range; exposing units through the C interface; envelope curve shapes.

## Decisions

1. **Non-finite reads as the declared default.** VST3, AU and CLAP all guarantee a parameter value inside its range.
   The clamp already visits every sample of a ranged input, so it replaces NaN and the infinities there, with no
   allocation. The default is chosen over the nearest bound because several modules (`sample_player`, `sample_slicer`)
   already read a non-finite value as their default, so one rule now covers every ranged input. Alternative rejected:
   clamp infinities to the bounds and NaN to the default, which gives two rules and changes the sample modules.
2. **Spectral threshold is decibels.** The declaration (−100..0 dB, default −40 dB) is the conventional one; the DSP
   mapping was the outlier. The render path reads the value as dB directly.
   **Deviation, raised with the owner on #62:** the gate compares the value with the raw FFT bin magnitude, which is
   not normalised for window or frame size, so the decibels are not dBFS. At the default 2048-frame Hann window a
   full-scale sine reads about +54 dB, so the 0 dB maximum gates only below about −54 dBFS, and the old mapping's
   reach of +40 dB is gone. A plugin developer would expect dBFS independent of frame size. Normalising the bins is a
   separate change because it alters what every existing threshold value means.
3. **ADSR times are milliseconds.** Envelope times in every mainstream synth are times. The dual reading made values
   between 0 and 1 jump (1.0 meant the maximum, 1.1 meant 1.1 ms). The render path reads milliseconds across the
   declared range. A stage of zero length is skipped; a release of zero ends at once.
4. **Saturator inputs stay normalised.** No declaration existed, so the DSP mapping is the only contract and checked-in
   patches cable 0..1 values. The fix is the missing defaults: `drive` 0 (0 dB), `bias` 0.5 (no offset),
   `curve_select` 0 (tanh). Moving these to dB and a signed offset is left to the typed-domain work recorded in #8.
5. **Exemption lists are deleted**, with their guard tests, since nothing is exempt. The unit guard now covers every
   ranged input with no exception.

## Risks / Trade-offs

- A patch relying on normalised ADSR times or a 0..1 spectral threshold changes sound → no checked-in patch does;
  the changes are listed as breaking in the proposal and on #62.
- `tb303-acid.yaml` exposes `filter_decay_ms` up to 3000, and values above 1000 now take effect. Its recorded
  baseline does not move because that render pins the filter open.
- `attack: 0` is now a true zero attack, which can click on a tonal source → this is what the value says, and drum
  voices want it. Render baselines for affected patches are re-recorded and the differences reviewed.
