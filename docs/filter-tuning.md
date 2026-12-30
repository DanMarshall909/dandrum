# Tuning the Moog filter

A `filter` with `algorithm: moog` can take a list of `adjustments`. Each one has a type, a place where it acts and an
amount:

```yaml
- id: filter
  type: filter
  static:
    algorithm: moog
    adjustments:
      - { name: weight, type: bass_compensation, amount: 0.5 }
      - { name: dirt, type: saturate, at: feedback, shape: diode, amount: 0.3 }
      - { name: tight, type: low_cut, at: feedback, frequency: 120 }
```

You choose each `name`, and it becomes a control input: here `filter.weight`, `filter.dirt` and `filter.tight`. A knob,
MIDI, an envelope or an LFO can move it while it plays. The value in the list is where it starts.

## Types

| Type | Settings | What it does |
| --- | --- | --- |
| `saturate` | `at`, `shape`, `amount` 0 to 1, `bias` -1 to 1 | Distorts. `amount` 0 leaves the sound alone |
| `low_cut` | `at`, `frequency` 20 to 20000 Hz | Removes lows, 6 dB per octave |
| `high_cut` | `at`, `frequency` 20 to 20000 Hz | Removes highs, 6 dB per octave |
| `bass_compensation` | `amount` 0 to 1 | Gives back that share of the bass that resonance takes |

Shapes: `smooth` rounds off up to a ceiling, `hard` cuts off at the ceiling, and `diode` rounds off early without one.
`bias` makes the two halves of a wave bend differently, which adds even harmonics. It has an input too: `dirt_bias`.
Inside the filter it also changes quiet sounds. In the `stages` it turns them down: a `smooth` shape with an `amount` of
0.5 loses 27 dB at a bias of 0.3, and near 1 the filter goes silent. In the `feedback` it weakens the resonance, so some
bass comes back. Start with small values there.

## Places

| `at` | Effect |
| --- | --- |
| `input` | Everything the filter hears. The filter then smooths the new harmonics |
| `feedback` | Only the resonance. Saturation tames loud resonance, and cuts choose which frequencies resonate |
| `stages` | Saturation before each of the four stages, as in the circuit. The densest |
| `output` | After the filter, so new harmonics stay bright |

Adjustments at one place act in the order of the list.

## Good to know

- `bass_compensation` and `saturate` can make a sound louder. Lower a `gain` after the filter.
- A cut in the feedback moves the note the filter plays at high resonance. A `high_cut` lowers it and starts it sooner; a
  `low_cut` raises it and may stop it.
- A `saturate` with a bias can leave a constant offset. A `low_cut` at the `output` removes it.
- `hard` at a high amount can add harsh tones that are out of tune, most on high notes. `oversampling: 2` beside
  `algorithm` in `static` makes them much quieter and gives high cutoffs a truer slope. It about doubles the cost.
  It also delays the sound by about 3 samples, and the very highest frequencies by more, which colours the highs if you
  mix the filtered sound with the dry one.
- A list takes up to eight adjustments. Only `algorithm: moog` takes one.
- `algorithm: diode_ladder` gives the softer slope of a TB-303. It sounds darker than the Moog ladder at the same `cutoff`.
  With resonance it loses more bass: 4 dB more at 0.25, and about as much at 0.9. Below some 40 Hz resonance fades out,
  so the very lowest notes come back up. Follow it with a low cut, as the original does. It takes `oversampling` but no adjustments yet.
- To make your own named filter sound, put the filter in a `module_definitions` entry and give that the knobs you want.

To find the settings that match a piece of real equipment, see [matching our sound to real hardware](filter-matching.md).
