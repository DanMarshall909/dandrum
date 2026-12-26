## ADDED Requirements

### Requirement: ADSR times are milliseconds

The `adsr` inputs `attack`, `decay` and `release` SHALL be times in milliseconds across their whole
declared range and SHALL declare the `ms` unit. A stage whose time is shorter than one frame SHALL
be skipped, and a release shorter than one frame SHALL end the envelope at the note off.

#### Scenario: A time of one is one millisecond

- **WHEN** an `adsr` with `attack: 1`, `decay: 1` and `sustain: 0.5` is gated at 1 kHz
- **THEN** its first four frames SHALL be `0.0`, `1.0`, `0.5`, `0.5`

#### Scenario: Zero attack and decay start at the sustain level

- **WHEN** an `adsr` with `attack: 0`, `decay: 0` and `sustain: 0.5` is gated
- **THEN** its first frame SHALL be `0.5`

#### Scenario: Zero release is silent at the note off

- **WHEN** an `adsr` holding a level of `1.0` with `release: 0` receives a note off
- **THEN** the frame of the note off SHALL be `0.0`

#### Scenario: Times take effect across the declared range

- **WHEN** an `adsr` runs at 1 kHz with an attack of 400 ms, a decay of 4000 ms to a sustain of
  `0.0`, or a release of 8000 ms from `1.0`
- **THEN** the attack SHALL read `0.25` after 100 frames, the decay `0.75` after 1000 frames and
  the release `0.75` after 2000 frames

### Requirement: An unconnected saturator is neutral

The `saturator` inputs `drive`, `bias` and `curve_select` SHALL be normalised inputs from 0 to 1
with defaults of `0.0`, `0.5` and `0.0`: no drive, no offset and the `tanh` curve. A `bias` of
`0.5` SHALL add no offset to the signal.

#### Scenario: An unconnected saturator adds no offset

- **WHEN** a `saturator` with no control input connected receives silence
- **THEN** its output SHALL be silence
- **AND** when it receives a constant `0.25` its output SHALL equal `tanh(0.25)`
