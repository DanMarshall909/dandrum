## ADDED Requirements

### Requirement: The playable TB-303 has adjustable imperfections

The playable TB-303 SHALL have `drift` (pitch and cutoff wander), `noise` (hiss into the filter) and `variation` (how far the machine picked by `unit`, 1 to 16, strays in tuning, cutoff, resonance, envelope modulation and decay). All three SHALL start at 0, where they change nothing.

#### Scenario: Imperfections are off at 0

- **WHEN** `drift`, `noise` and `variation` are at 0
- **THEN** every `unit` SHALL give the same samples

#### Scenario: Imperfections can be turned up

- **WHEN** one of them goes from 0 to 0.5 and to 1
- **THEN** the sound SHALL change, and more so at 1, two units SHALL differ, and one unit SHALL sound the same every time

#### Scenario: Imperfect notes stay in tune

- **WHEN** a note plays for 10 s with `drift` at 1, or on each unit with `variation` at 1
- **THEN** its pitch SHALL stray up to 0.27 of a semitone with `drift` and 0.21 with `variation`, and no further

#### Scenario: Drift and variation reach the filter

- **WHEN** a note plays with `drift` at 1, or on each unit with `variation` at 1
- **THEN** `drift` SHALL move the cutoff, and units SHALL differ in cutoff, resonance, envelope modulation and decay

## MODIFIED Requirements

### Requirement: A playable TB-303 follows the recordings of a real one

`examples/patches/tb303.yaml` SHALL be a monophonic TB-303 for Dandrum Patch Player, with knobs for tuning, waveform, cutoff, resonance, envelope modulation, decay, accent, slide time and level. From `cutoff` to `accent` a knob SHALL do what the hardware's does at the same position. Tone and fade SHALL follow recordings of the hardware.

#### Scenario: Notes have the harmonics of a TB-303

- **WHEN** six notes recorded from a TB-303, dark to bright, saw and square, plain and accented, are played with the same knobs
- **THEN** their first 12 harmonics SHALL be within 2 dB of the recording, 100 ms and 600 ms in

#### Scenario: A held note fades and a released one ends

- **WHEN** a note is held for a second without envelope modulation or resonance and then released
- **THEN** it SHALL lose 2.5 to 3.5 dB from 400 ms to 900 ms, and be silent 100 ms after its release

#### Scenario: The default level does not clip

- **WHEN** an accented note plays at the default level, with waveform, cutoff, resonance, envelope modulation and accent each at either end
- **THEN** it SHALL be audible and peak below full scale

#### Scenario: The level knob

- **WHEN** `level` is at its bottom or its top
- **THEN** the patch SHALL be silent, or 4.4 dB louder than at its default

#### Scenario: The tuning knob moves in semitones

- **WHEN** `tune` is 12
- **THEN** a note SHALL sound an octave higher

#### Scenario: The TB-303 plays in Dandrum Patch Player

- **WHEN** the player opens the patch and the host sends a note
- **THEN** every control SHALL appear as a bindable port, and the note SHALL sound on both sides

### Requirement: The playable TB-303 is phrased by velocity and overlap

A note at velocity 100 or more SHALL be accented: it starts louder, brighter when `accent` is up, and always has the shortest filter decay. Below that, velocity SHALL change nothing. A note that starts before the last one ends SHALL slide to its pitch without restarting the envelopes. Any other note SHALL start afresh, without a gap in the sound.

#### Scenario: Velocity switches the accent

- **WHEN** notes play at velocities 1, 99, 100 and 127
- **THEN** the first two SHALL be equal, the last two SHALL be equal, an accent SHALL start 2 to 8 dB louder, and a full accent SHALL be brighter

#### Scenario: Accented notes ignore the decay knob

- **WHEN** `decay` goes from 0 to 1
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

### Requirement: The playable TB-303 follows the original's oscillator and accent circuits

The playable TB-303 SHALL use the saw and square modelled on the original's circuit. Its accent SHALL sweep the filter through `accent_sweep`, set by the `resonance` knob, and SHALL add loudness only above a threshold.

#### Scenario: Accents in a row climb

- **WHEN** four accented sixteenths play at 120 bpm with `resonance` and `accent` up
- **THEN** the fourth SHALL be at least 2 dB brighter than the first, plain notes SHALL stay alike, and without resonance accents SHALL climb less than half as much

#### Scenario: Resonance softens the accent

- **WHEN** a full accent plays with `resonance` at 0 and at 1
- **THEN** its start SHALL be at least 4 dB less bright at 1

#### Scenario: Small accents add no loudness

- **WHEN** accented notes play with `accent` at 0.25, 0.5, 0.75 and 1
- **THEN** they SHALL start within 0.2 dB of a plain note at 0.25, and 1.3, 3.3 and 4.8 dB louder at the others, within 1 dB

#### Scenario: The square changes with pitch

- **WHEN** the square plays one octave and three octaves above a low C
- **THEN** its second harmonic SHALL be at least 3 dB stronger on the higher note
