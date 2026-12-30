## ADDED Requirements

### Requirement: A Moog filter can run at twice the sample rate

A `filter` SHALL accept a static `oversampling` of 1 or 2, with 1 as the default. At 1 the filter SHALL render as without the setting. At 2 a Moog filter, with its adjustments, SHALL run at twice the sample rate, so that its harmonics fold back less and a high `cutoff` keeps more of its slope. The conversions SHALL keep every level up to 20 kHz at 48 kHz. A setting that cannot work SHALL be refused with the reason.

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
