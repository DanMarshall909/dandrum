## ADDED Requirements

### Requirement: The playable TB-303 follows the original's oscillator and accent circuits

The playable TB-303 SHALL use the saw and square modelled on the original's circuit. Its accent SHALL sweep the filter through `accent_sweep`, set by the `resonance` knob.

#### Scenario: Accents in a row climb

- **WHEN** four accented sixteenths play at 120 bpm with `resonance` and `accent` up
- **THEN** the fourth SHALL be at least 2 dB brighter than the first, plain notes SHALL stay alike, and without resonance accents SHALL climb less than half as much

#### Scenario: Resonance softens the accent

- **WHEN** a full accent plays with `resonance` at 0 and at 1
- **THEN** its start SHALL be at least 4 dB less bright at 1

#### Scenario: The square changes with pitch

- **WHEN** the square plays one octave and three octaves above a low C
- **THEN** its second harmonic SHALL be at least 3 dB stronger on the higher note
