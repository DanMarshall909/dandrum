## ADDED Requirements

### Requirement: A playable TB-303 follows the recordings of a real one

`examples/patches/tb303.yaml` SHALL be a monophonic TB-303 for Dandrum Patch Player, with knobs for tuning, waveform, cutoff, resonance, envelope modulation, decay, accent, slide time and level. Its tone and fade SHALL follow recordings of the hardware.

#### Scenario: Notes have the harmonics of a TB-303

- **WHEN** six notes recorded from a TB-303, dark to bright, saw and square, plain and accented, are played with the same knobs
- **THEN** their first 12 harmonics SHALL be within 2.5 dB of the recording, 100 ms and 600 ms in

#### Scenario: A held note fades and a released one ends

- **WHEN** a note is held for a second without envelope modulation and then released
- **THEN** it SHALL lose 2 to 6 dB from 400 ms to 900 ms, and be silent 100 ms after its release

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

- **WHEN** `decay_ms` goes from 300 to 3800
- **THEN** a plain note SHALL stay bright for longer and an accented note SHALL NOT change

#### Scenario: Overlapping notes slide

- **WHEN** a second note starts 10 ms before the first ends, or 10 ms after
- **THEN** only the first SHALL glide, and only the second SHALL open the filter again

#### Scenario: Slides and accents combine

- **WHEN** a slide leads into or out of an accented note
- **THEN** an accent SHALL make the note louder without shutting the filter, and its end SHALL NOT open the filter again

#### Scenario: The slide knob sets the glide

- **WHEN** `slide_ms` is 1, 22 or 100
- **THEN** each SHALL glide more slowly than the one before, and 22 SHALL be the default

#### Scenario: Back-to-back notes do not drop out

- **WHEN** a note starts on the frame where the last one ends
- **THEN** the level SHALL NOT dip by more than 1 dB
