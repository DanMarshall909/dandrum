## ADDED Requirements

### Requirement: Oscillator offers waveforms modelled on a circuit

`oscillator` SHALL offer `clean_saw`, a saw that folds no audible harmonics back down, and `transistor_square`, the square of a TB-303 after its service schematic. The square SHALL change its width and shape with the pitch, and SHALL be as loud against `clean_saw` as in recordings of the hardware. Existing waveforms SHALL NOT change.

#### Scenario: The square matches the recordings

- **WHEN** `transistor_square` and `clean_saw` play a low C
- **THEN** the levels of the square's first 12 harmonics against the saw's SHALL be within 1 dB of the recordings

#### Scenario: The square narrows with pitch

- **WHEN** the pitch rises from 32.7 Hz to 261.6 Hz
- **THEN** the pulse SHALL narrow from 61 % of a cycle to 44 %, within 3 % at each octave

#### Scenario: High notes stay clean

- **WHEN** either waveform plays at 1244.5 Hz and a sample rate of 48 kHz
- **THEN** anything between its harmonics below 10 kHz SHALL be at least 60 dB below the note

### Requirement: Accent sweep keeps charge between accents

`accent_sweep` SHALL pass its `value` less `threshold` through the accent circuit of a TB-303. At `resonance` 0 its output SHALL follow an accent at once. At `resonance` 1 it SHALL swell and lag, and each of several close accents SHALL start from the charge the last one left. A new voice and a reset SHALL start without charge.

#### Scenario: Close accents climb

- **WHEN** four accents follow each other by 125 ms at `resonance` 1
- **THEN** each SHALL peak above the one before, and accents 3 s apart SHALL peak alike

#### Scenario: Resonance softens the start

- **WHEN** an accent starts from no charge
- **THEN** at `resonance` 0 the output SHALL jump, and at 1 it SHALL rise from 0 to a lower peak

#### Scenario: Small accents are blocked

- **WHEN** `value` is not above `threshold`
- **THEN** the output SHALL be 0 if there is no charge
