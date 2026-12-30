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

## MODIFIED Requirements

### Requirement: The playable TB-303 is phrased by velocity and overlap

A note at velocity 100 or more SHALL be accented: it starts louder, brighter when `accent` is up, and always has the shortest filter decay. Below that, velocity SHALL change nothing. A note that starts before the last one ends SHALL slide to its pitch without restarting the envelopes. Any other note SHALL start afresh, without a gap in the sound.

#### Scenario: Velocity switches the accent

- **WHEN** notes play at velocities 1, 99, 100 and 127
- **THEN** the first two SHALL be equal, the last two SHALL be equal, an accent SHALL start 2 to 8 dB louder, and a full accent SHALL be brighter

#### Scenario: Accented notes ignore the decay knob

- **WHEN** `decay_ms` goes from 300 to 3800
- **THEN** a plain note SHALL stay bright for longer and an accented note SHALL change by less than 0.25 dB

#### Scenario: Overlapping notes slide

- **WHEN** a second note starts 10 ms before the first ends, or 10 ms after
- **THEN** only the first SHALL glide, and only the second SHALL open the filter again

#### Scenario: Slides and accents combine

- **WHEN** a slide leads into or out of an accented note
- **THEN** an accent SHALL make the note louder, start at most 1.5 dB darker, and its end SHALL NOT open the filter again

#### Scenario: The slide knob sets the glide

- **WHEN** `slide_ms` is 1, 22 or 100
- **THEN** each SHALL glide more slowly than the one before, and 22 SHALL be the default

#### Scenario: Back-to-back notes do not drop out

- **WHEN** a note starts on the frame where the last one ends
- **THEN** the level SHALL NOT dip by more than 1 dB
