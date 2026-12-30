## MODIFIED Requirements

### Requirement: Diode ladder filter follows the TB-303

With `algorithm: diode_ladder` a `filter` SHALL be a low-pass of four stages that load each other, as in the TB-303. It SHALL solve its feedback within each sample, ring at its cutoff, and sustain itself only near full resonance. A low cut of 43 Hz SHALL act on its feedback, and 0.165 of the feedback SHALL be added to its gain, as the original's coupling capacitors and amplifier do. It SHALL accept `oversampling`, and SHALL refuse `adjustments` with the reason.

#### Scenario: The diode ladder steepens gradually

- **WHEN** a quiet sine passes a diode ladder at 1 kHz without resonance, at 48 kHz
- **THEN** it SHALL be 3.0 dB down at 100 Hz, 10.6 dB at 300 Hz, 25.3 dB at 1 kHz and 58.0 dB at 4 kHz, within 0.05 dB

#### Scenario: The diode ladder matches a recorded TB-303 note

- **WHEN** an ideal saw passes a diode ladder tuned to a dark note of a TB-303, and one low cut
- **THEN** the first 12 harmonics SHALL be within 0.2 dB of the recording

#### Scenario: The diode ladder rings at its cutoff

- **WHEN** an impulse passes a diode ladder at 4 kHz or 8 kHz, at 44.1 or 96 kHz
- **THEN** it SHALL sustain a tone within 1.5 % of the cutoff at a `resonance` of 1, and die away at 0.9

#### Scenario: Diode ladder resonance follows the circuit into the bass

- **WHEN** quiet sines from 30 to 950 Hz pass a diode ladder at 1 kHz with `resonance` at 0.25, 0.5 or 0.65
- **THEN** each SHALL be within 0.1 dB of the response of the ladder, its feedback, the low cut and the added gain

#### Scenario: A diode ladder stays bounded

- **WHEN** the input is far too loud, the settings of a diode ladder jump, its cutoff is 0 Hz, or its sound ends
- **THEN** its feedback SHALL still balance, its output SHALL stay below 4, and it SHALL fade to exact silence

#### Scenario: A diode ladder in a patch

- **WHEN** a patch sets `algorithm: diode_ladder`, with or without `oversampling: 2`
- **THEN** it SHALL render without allocation, and a new or stolen voice SHALL start empty

#### Scenario: A diode ladder refuses adjustments

- **WHEN** a diode ladder has a list of `adjustments`
- **THEN** the patch SHALL be refused with the reason
