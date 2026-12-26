## Context

`CombFilter` resizes a circular buffer in place and reads one slot ahead of the write position. `Convolution` multiplies each new input spectrum with every impulse-response partition and writes each product at `partition × 512` into a 1024-sample output buffer of which only the first 512 samples are read.

Guiding principle: behave as a plugin developer expects unless there is an excellent reason not to.

## Goals / Non-Goals

**Goals:** conventional comb cutoff; exact, glitch-free comb delay changes; correct convolution for any impulse-response length; aligned wet/dry; no audio-thread allocation.

**Non-Goals:** lower convolution latency; spreading the per-block work over several callbacks; interpolated (fractional) comb delay.

## Decisions

1. **Comb cutoff is a frequency.** The comb drops its own `set_cutoff_control` and implements `set_cutoff(hz)`, so it shares the trait's 20 Hz–8 kHz exponential curve. Delay = round(sample rate ÷ hz), at least one sample. This is what Serum, Vital and Ableton's resonators do: cutoff tracks pitch. Alternative considered: keep the linear 1–100 ms mapping and only reverse it — rejected because equal knob movement would not be equal pitch movement.
2. **Comb uses a fixed-length line with a moving read tap.** The line is allocated once for the longest delay (sample rate ÷ 20 Hz). The read position is `write − delay`. Changing the delay moves only the tap, so held samples stay in order and nothing is dropped. Reading before writing at that slot gives a delay of exactly N samples.
3. **Convolution uses a frequency-domain delay line.** Keep the last P input spectra in a ring (P = number of partitions). For each completed 512-sample block: transform the input, sum `spectrum[n−k] × partition[k]` over k, run one inverse transform, output the first 512 samples plus the saved overlap, and save the last 512 as the next overlap. One inverse transform per block replaces P of them. All buffers are sized in `load_ir`, which runs at preparation.
4. **Dry signal is delayed by the latency.** The input block buffer already holds the sample from 512 frames ago at the write position, so the dry tap reads it before overwriting. With no impulse response the module is a 512-sample delay, matching its declared latency. Convention: a plugin that reports latency delays its own dry path to match.

## Risks / Trade-offs

- Comb `cutoff` values in user patches now mean something different → no checked-in patch uses comb; recorded as BREAKING.
- All convolution work for a block still lands on the callback that completes it → acceptable; cost is now P multiply-adds and one transform instead of P transforms. Recorded on #62 as a possible follow-up.
- Rounding the comb delay to whole samples detunes high notes slightly → out of scope (fractional delay).
