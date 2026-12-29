## Purpose

Specify the standard library module that brightens a sound with new harmonics.

## Requirements

### Requirement: The standard library provides an exciter

The standard library SHALL provide an `exciter` defined module that adds harmonics of the content above its `frequency` input to the unchanged input, at a level set by `amount`. `drive` SHALL set how hard that content is distorted.

#### Scenario: A bright sound gains harmonics

- **WHEN** a 5 kHz tone with a peak of 0.25 passes through an `exciter` with its default settings
- **THEN** the output SHALL contain 10 kHz and 15 kHz at -38.4 and -32.2 dBFS, within 0.5 dB
- **AND** a silent channel beside it SHALL stay silent

#### Scenario: A low sound is left alone

- **WHEN** a steady 100 Hz tone passes through an `exciter` with its default settings
- **THEN** every output sample SHALL be within 0.001 of the input

#### Scenario: No amount leaves the sound unchanged

- **WHEN** `amount` is 0
- **THEN** the output SHALL equal the input

#### Scenario: Silence stays silent

- **WHEN** the input is silent and `amount` and `drive` are at their maximum
- **THEN** every output sample SHALL be 0, including the first

#### Scenario: An instance without settings uses the module's own

- **WHEN** a patch places an `exciter` and sets none of its inputs
- **THEN** it SHALL sound the same as one set to the documented defaults

#### Scenario: Channel count follows the instance

- **WHEN** an instance sets the static `channels` to 1
- **THEN** the output SHALL equal one side of the stereo module fed the same signal
