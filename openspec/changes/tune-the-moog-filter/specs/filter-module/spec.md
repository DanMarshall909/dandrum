## ADDED Requirements

### Requirement: The Moog filter has tuning controls

The `filter` SHALL expose the Control inputs `bass_compensation` and `drive`, each with the range 0 to 1 and the default 0, at which the Moog filter is the plain ladder. `bass_compensation` SHALL give back that share of the low-frequency level that resonance takes. `drive` SHALL raise the input by up to 24 dB before the ladder saturates, evenly in decibels, with no make-up of the level. The other algorithms SHALL ignore both. A non-finite value SHALL read as the default.

#### Scenario: Bass compensation gives back the bass that resonance takes

- **WHEN** a quiet constant passes a Moog filter with `resonance` at 0.9 and `bass_compensation` at 0, 0.5 or 1
- **THEN** its level SHALL settle at -13.6, -4.4 or 0 dB

#### Scenario: Drive pushes the sound into saturation

- **WHEN** a constant 0.1 passes a Moog filter with `resonance` at 0 and `drive` at 0, 0.5 or 1
- **THEN** the output SHALL settle at 0.0997, 0.3783 or 0.9193

#### Scenario: Tuning acts on the Moog filter only

- **WHEN** `bass_compensation` or `drive` moves from 0 to 1
- **THEN** the render SHALL change with `algorithm: moog`, and SHALL NOT change with a biquad or a comb

#### Scenario: Tuning beyond its range reads as the nearest end

- **WHEN** a cable carries -1 or 2 into `bass_compensation` or `drive`
- **THEN** the filter SHALL render exactly as it does at 0, or at 1

#### Scenario: Tuning keeps the feedback solved within the sample

- **WHEN** a square wave at twice full scale passes a Moog filter with `resonance` at 0.9 and both tuning inputs at 1
- **THEN** the output SHALL stay within 0.001 of the exact solution of the ladder at 1, 8 and 20 kHz
