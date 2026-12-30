## ADDED Requirements

### Requirement: Diode ladder filter follows the TB-303

With `algorithm: diode_ladder` a `filter` SHALL be a low-pass of four stages that load each other, as in the TB-303. It SHALL solve its feedback within each sample, ring at its cutoff, and sustain itself only near full resonance. Resonance SHALL take half as many decibels from the lows as its feedback alone would. It SHALL accept `oversampling`, and SHALL refuse `adjustments` with the reason.

#### Scenario: The diode ladder steepens gradually

- **WHEN** a quiet sine passes a diode ladder at 1 kHz without resonance, at 48 kHz
- **THEN** it SHALL be 3.0 dB down at 100 Hz, 10.6 dB at 300 Hz, 25.3 dB at 1 kHz and 58.0 dB at 4 kHz, within 0.05 dB

#### Scenario: The diode ladder matches a recorded TB-303 note

- **WHEN** an ideal saw passes a diode ladder tuned to a dark note of a TB-303, and one low cut
- **THEN** the first 12 harmonics SHALL be within 0.2 dB of the recording

#### Scenario: The diode ladder rings at its cutoff

- **WHEN** an impulse passes a diode ladder at 200 Hz, 1 kHz or 8 kHz, at 44.1 or 96 kHz
- **THEN** it SHALL sustain a tone within 1.5 % of the cutoff at a `resonance` of 1, and die away at 0.9

#### Scenario: Diode ladder resonance keeps half of the bass

- **WHEN** a quiet constant passes a diode ladder with `resonance` at 0, 0.25, 0.5 or 0.9
- **THEN** it SHALL be 0, 7.7, 10.3 or 12.6 dB down

#### Scenario: A diode ladder stays bounded

- **WHEN** the input is far too loud, the settings of a diode ladder jump, its cutoff is 0 Hz, or its sound ends
- **THEN** its feedback SHALL still balance, its output SHALL stay below 4, and it SHALL fade to exact silence

#### Scenario: A diode ladder in a patch

- **WHEN** a patch sets `algorithm: diode_ladder`, with or without `oversampling: 2`
- **THEN** it SHALL render without allocation, and a new or stolen voice SHALL start empty

#### Scenario: A diode ladder refuses adjustments

- **WHEN** a diode ladder has a list of `adjustments`
- **THEN** the patch SHALL be refused with the reason

## MODIFIED Requirements

### Requirement: Filter module supports multiple algorithms

The system SHALL include a `filter` built-in module type with a configurable `algorithm` parameter (`biquad`, `moog`,
`diode_ladder`, `comb`). The module SHALL expose a single `audio_in` (Audio) input and `audio_out` (Audio) output. Control inputs (
`cutoff`, `resonance`, `gain`) SHALL adapt their semantics to the active algorithm. The `mode` parameter is specific to
the `biquad` algorithm.

#### Scenario: Filter module with biquad algorithm provides LP/HP/PEQ modes

- **WHEN** a filter module is configured with `algorithm: biquad` and `mode: lowpass`
- **THEN** the filter SHALL apply a low-pass biquad filter
- **WHEN** `mode: highpass`
- **THEN** the filter SHALL apply a high-pass biquad filter
- **WHEN** `mode: peaking`
- **THEN** the filter SHALL apply a peaking EQ filter

#### Scenario: Moog ladder algorithm provides 4-pole resonant low-pass

- **WHEN** a filter module is configured with `algorithm: moog`
- **THEN** the filter SHALL apply a 4-pole low-pass ladder filter

#### Scenario: Comb algorithm provides delay-based filtering

- **WHEN** a filter module is configured with `algorithm: comb` and `comb_type: feedback`
- **THEN** the filter SHALL apply a feedback comb filter
- **WHEN** `comb_type: feedforward`
- **THEN** the filter SHALL apply a feedforward comb filter

### Requirement: A Moog filter can run at twice the sample rate

A `filter` SHALL accept a static `oversampling` of 1 or 2, with 1 as the default. At 1 the filter SHALL render as without the setting. At 2 a Moog or diode ladder, with its adjustments, SHALL run at twice the sample rate, so that its harmonics fold back less and a high `cutoff` keeps more of its slope. The conversions SHALL keep every level up to 20 kHz at 48 kHz. A setting that cannot work SHALL be refused with the reason.

#### Scenario: Oversampling is off by default

- **WHEN** a Moog filter has an `oversampling` of 1, or none, or 2
- **THEN** the first two SHALL render the same samples, and the third SHALL differ

#### Scenario: The conversions keep audible levels

- **WHEN** a sine at 20 Hz, 1, 10 or 20 kHz passes the conversions at 48 kHz without a filter
- **THEN** its level SHALL stay within 0.001 dB

#### Scenario: Harmonics fold back less

- **WHEN** a 7 kHz sine is clipped hard inside a filter at 48 kHz
- **THEN** the false tone at 13 kHz SHALL be at least 35 dB lower with oversampling than without

#### Scenario: A high cutoff keeps more of its slope

- **WHEN** a quiet 18 kHz sine passes a filter at 12 kHz without resonance, at 48 kHz
- **THEN** it SHALL be 22.3 dB down with oversampling and 33.4 dB without, where an analog filter gives 20.5 dB

#### Scenario: An oversampled tail ends

- **WHEN** a sound stops, or a voice is stolen or reset
- **THEN** the filter SHALL fade to exact silence, and a new voice SHALL start empty

#### Scenario: An oversampling that cannot work is refused

- **WHEN** `oversampling` is neither 1 nor 2, or is 2 with another algorithm
- **THEN** the patch SHALL be refused with the reason
