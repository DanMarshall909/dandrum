# Tuning the Moog filter

`filter` with `algorithm: moog` has four inputs that set its sound. Each is a control input, so a knob, MIDI, an envelope
or an LFO can move it while it plays.

| Input | Range | Default | What it does |
| --- | --- | --- | --- |
| `cutoff` | 0 to 1.2 | 400 Hz | 0 is 20 Hz, 1 is 20 kHz, evenly in pitch |
| `resonance` | 0 to 1 | 0 | Emphasis at the cutoff; from about 0.95 the filter plays its own note |
| `bass_compensation` | 0 to 1 | 0 | Gives back that share of the bass that resonance takes |
| `drive` | 0 to 1 | 0 | Up to 24 dB more input before the filter saturates |

```yaml
- { id: filter, type: filter, static: { algorithm: moog }, defaults: { resonance: 0.6, bass_compensation: 0.5, drive: 0.25 } }
```

Starting points:

- **Classic ladder:** both at 0. The sound thins out as resonance rises.
- **Resonant bass that keeps its weight:** `bass_compensation` near 0.5.
- **Dirty or squashed:** raise `drive`. Resonance stands out less, because the input saturates.

Both inputs make a sound louder and nothing makes the level up again, so lower a `gain` after the filter. To change how a
knob feels, put a `curve_mapper` before `cutoff` or `resonance`. The biquad and comb algorithms ignore
`bass_compensation` and `drive`.
