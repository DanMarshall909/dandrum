# Matching our sound to real hardware

How to compare a Dandrum filter or effect with a recording of real equipment, find the settings that bring them
together, and tell what is still missing. The tool is
[`match_filter`](../src/rust-engine/examples/match_filter.rs); it fits the Moog filter. The method carries over to
saturation and dynamics.

## What a recording must offer

1. **The dry sound and the processed one**, from the same take. This allows a comparison sample by sample.
2. **Known settings.** Without them the search must estimate the knobs, and can hide a fault behind odd knob movements.
3. Failing the first, a known note and waveform. Then only spectra and movement can be compared.

Recordings are usually copyrighted. Keep them and anything made from them in `.git/codex/`, never in the repository.

## Steps

1. **Line the two up.** Find the delay by cross-correlation, then refine it to a tenth of a sample or so. Check the
   polarity. Shift with a windowed sinc: cubic interpolation dulls the highs, and the filter gets the blame.
2. **Read off what you can.** The level of an open filter gives the output gain. The loss of bass gives the resonance.
   Every number read from the recording is one the search cannot misuse.
3. **Model the equipment around the filter.** Coupling capacitors cut the lowest bass and turn its phase. Two gentle low
   cuts explained more of the Moog Ladder than any adjustment did.
4. **Hold still what a player holds still.** Give the resonance one value per clip and let only the cutoff move.
5. **Search coarse to fine.** Scan the range, then keep halving the step around the best value. Follow several paths of
   the cutoff at once, because a good early step can lead to a bad later one.
6. **Fit our own filter to itself.** Use its output as the recording. The score is the best that the search can reach. If
   it is poor, the clip says nothing about the filter.
7. **Change one thing at a time** from the best settings so far, and ask for a gain well above the scatter.
8. **Score clips that chose nothing.** Keep some back from the start.
9. **Look at when and where the error is.** A few moments, or one band, usually hold most of it. See below.
10. **Test the feature as it will run.** Doubling the rate of whole recordings beforehand promised 2 dB. The setting in the
    engine, whose conversions must be quick, gave 2 dB on the two open notes and nothing on the rest.
11. **Listen.** Write each clip from the hardware, then from us.

## Reading the score

The score is the energy of the difference over the energy of the recording, both with the highs raised. -10 dB leaves a
difference of 32 % of the level, -20 dB 10 %, and -30 dB 3 %. Compare scores only when the clips and the weighting of the
highs are the same. Check that a clip is not silence between notes: its score says nothing.

| What is left over | What it points to |
| --- | --- |
| The same error at all frequencies | A gain, or the delay |
| Error that grows with frequency | The delay, the interpolation, or a filter that needs a higher rate |
| Error at the start of notes | Steps of the cutoff path that are too long, or a different envelope |
| Harmonics that grow with level | The shape of a saturation, or its bias |
| Distortion that depends on what came before | Saturation with memory, as in transformers and tape |
| Tones unrelated to the note | Aliasing |
| Wrong slope around the cutoff | Stages that differ, or a mix of stages |
| Level that swells or dips | Compression, or a cutoff that follows the level |

A free-running oscillation has a phase of its own, so waveforms cannot be compared there. Compare spectra.

## Ways to search

| Technique | Use |
| --- | --- |
| Interval halving, golden section | One knob with one best value |
| Coordinate descent | A few knobs that hardly affect each other |
| Beam search, dynamic programming | A knob that moves over time |
| Variable projection | A setting that only scales the result, such as a gain: calculate it |
| Levenberg-Marquardt | Several linked knobs, near the answer |
| CMA-ES, many starting points | Several linked knobs, far from the answer |
| L1 penalty | Keeping only the adjustments that earn their place |

The tool uses the first three. The others have not been tried here.

## Running it

```sh
ffmpeg -i dry.aif -ac 1 -f f32le dry.f32
ffmpeg -i wet.aif -ac 1 -f f32le wet.f32
./scripts/cargo run --release --example match_filter --manifest-path src/rust-engine/Cargo.toml -- \
  dry.f32 wet.f32 5+1.6,24+1.6 delay=0.604 polarity=-1 cut_in=5 cut_out=10 adjustments=list.yaml out=fitted
```

A clip is `start+length` in seconds. `adjustments` names a file with a list as in [filter tuning](filter-tuning.md).
`out` writes the fitted sound and cutoff path of each clip.

`oversampling=2` runs our filter as the setting of that name does. The recording then passes the same conversions, so that
their short delay does not count as an error.

## Results so far

**Moog Ladder** (Sound On Sound, [June 2012](https://www.soundonsound.com/reviews/moog-ladder-media)), a bass line before
and after the filter, settings unknown. Measured 2026-12-30 with `delay=0.60418367 polarity=-1 repeats=19.2
repeats_from=0.6 output_db=0.8 cut_in=5 cut_out=10`.

| Clips | Plain | `oversampling=2` |
| --- | --- | --- |
| Tuning: 5, 8, 11, 24, 30 and 55 s, 1.6 s each | -17.9 dB | -18.7 dB |
| Unseen: 3.4 (1.4 s), 26.2, 28.2 and 53 s | -18.3 dB | -18.1 dB |

- Oversampling helps the open notes at 5 s (1.9 dB) and 8 s (2.6 dB) only. No unseen clip confirms it, as none of them
  is as open. Each clip also gets its own cutoff and resonance, so "unseen" tests the shared settings alone.
- The plain filter is close already. No adjustment improved the match by more than 0.1 dB, and bass compensation made it
  worse, so the real filter loses bass as ours does.
- The clip at 57 s is left out. Its plain score has been -10.8 and -14.1 dB, so the search is unreliable there. The
  screaming notes from about 35 s are left out too, as the search could not match our own filter on them.
- Not tested: an overdriven input, and self-oscillation.

**TB-303** (the recordings listed below), which have no dry sound. The first saw note at each of a set's four knob
positions was compared with an ideal saw through a linear ladder, by the levels of its harmonics from 30 to 120 ms after
its start. Level, cutoff and resonance were free for each note, and each shape had one of four low cuts for each set.
Root-mean-square error over all harmonics, on 2026-12-30:

| Set, and the knob that moves | Moog ladder | Diode ladder |
| --- | --- | --- |
| A1, cutoff, the rest at 0 | 1.07 dB | 0.42 dB |
| A2, resonance, the rest at 0 | 1.24 dB | 0.39 dB |
| B1, cutoff, the rest at 25 % | 0.60 dB | 0.30 dB |
| B2, resonance, the rest at 25 % | 1.10 dB | 0.35 dB |
| C1, cutoff, the rest at 50 % | 0.79 dB | 0.41 dB |
| C2, resonance, the rest at 50 % | 1.00 dB | 0.50 dB |
| D1, cutoff, the rest at 75 % | 0.51 dB | 0.65 dB |
| E1, cutoff, the rest at 100 % | 0.21 dB | 0.21 dB |

- A diode ladder is `1 / (s^4 + 7s^3 + 15s^2 + 10s + 1 + k)`, a Moog ladder `1 / ((s + 1)^4 + k)`. The diode one starts
  to fall earlier and more gently. The difference is largest on dark notes. Halving one capacitor, as in the real
  circuit, changed little.
- The Moog shape fits D1 better, and E1 does not tell the two apart. Both have high settings.
- Allow only feedback below self-oscillation (`k` of 4 and 18.4), as a real filter could not hold more on a steady note.
- Stop at the first harmonic that is lost in noise. Counting the noise hid the difference between the shapes.
- Use a short window when the envelope moves the cutoff. Over 190 ms, which blurs the sweep, the Moog shape won B1, C1,
  D1 and E1. With 90 ms it won D1 only.
- `algorithm: diode_ladder` in the engine keeps the first 12 harmonics of the second note of A1 within 0.11 dB, the
  best of that set.
- Between 25 and 100 % resonance in A2, B2 and C2, the level falls by 43 to 68 % of the decibels that the feedback
  alone would take. [The circuit](../openspec/changes/match-the-tb303-filter-volume-and-knobs/design.md) explains it: the
  original adds part of its feedback to its output.
- Through the engine, over a second of five notes from A1 to D1, the diode ladder is 0.2 to 1.4 dB off and the Moog
  ladder 0.8 to 1.6 dB, each at its own best settings. High resonance and strong envelopes are the least alike.
- Not tested: distortion, accents, square notes, and the other sets.

## Recordings to try

| Source | Offers | Access |
| --- | --- | --- |
| [TB-303 reference recordings](http://www.dinsync.info/2010/02/tb-303-reference-recordings-for-x0xb0x.html) | One note at charted knob positions, no dry sound | Free download |
| [Moog Sub Phatty, 10,000 sounds](http://sellam.me/2018/01/01/Secret-Sauce-data.html) | One note with random settings of 29 controls, all listed, limited, CC BY 4.0 | Free download, 520 MB |
| [Neutron and Monologue filters](https://zenodo.org/records/17119646) | Filter recordings over cutoff and resonance | Zenodo |
| [SignalTrain LA-2A](https://zenodo.org/records/3824876) | Compressor before and after, known settings, 21 GB, CC BY 4.0 | Zenodo |
| [Overdrive pedals](https://zenodo.org/records/15389653) | Several pedals with one dry input, 45 GB | Zenodo |
| [SSL bus compressor](https://huggingface.co/datasets/amphion/SolidStateBusComp) | 220 settings | Terms to accept, reported as non-commercial |
