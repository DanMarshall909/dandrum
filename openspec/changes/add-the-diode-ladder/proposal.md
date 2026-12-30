## Why

Recordings of a TB-303 fit a diode ladder better than our Moog ladder in six of eight sets, most of all on dark notes: the
first 12 harmonics of the best note come within 0.11 dB, where the best Moog setting misses by 1.8 dB. The mean error of the
other three notes of that set is 0.3 to 0.6 dB, against 0.9 to 1.2 dB. The owner asked on
2026-12-30 to start on the 303. `improve-tb303-dsp-fidelity` had left this open until there was such evidence.

## What Changes

- `filter` takes `algorithm: diode_ladder`. No existing patch changes.

## Capabilities

### Modified Capabilities

- `filter-module`: adds the diode ladder, and lets it be oversampled.

## Impact

- `src/rust-engine/src/filter/diode_ladder.rs`, new. `tb303-acid.yaml` keeps its Moog filter until its settings are fitted.
