## MODIFIED Requirements

### Requirement: DelayLine SHALL support write and fractional read

The `DelayLine` SHALL provide `write(sample: f32)` to push a sample into the buffer, advancing the write head. It SHALL
provide `read(delay_samples: f32) -> f32` to read a sample from `delay_samples` samples in the past, with fractional
interpolation.

#### Scenario: Write then read at integer delay

- **WHEN** sample `1.0` is written, then sample `2.0` is written, then `read(1.0)` is called
- **THEN** the result SHALL be approximately `1.0` (the sample written one write ago)

#### Scenario: Read at fractional delay with linear interpolation

- **WHEN** sample `1.0` and `2.0` are written consecutively, then `read(0.5)` is called
- **THEN** the result SHALL be approximately `1.5` (midpoint between newest two samples)

#### Scenario: Read at the maximum delay

- **WHEN** `read(max_delay_samples())` is called after more samples than that are written, for any maximum, including
  an exact power of two
- **THEN** the result SHALL be the sample written that many samples before the newest one

### Requirement: DelayLine SHALL support modulation input

The `DelayLine` SHALL accept a modulation offset applied to the read position. Modulation SHALL be bipolar and additive
to the base delay time. The resulting read position SHALL be clamped to valid range.

#### Scenario: Modulation shifts read position

- **WHEN** base delay is `100` samples and modulation is `10.0` samples
- **THEN** the effective read position SHALL be `110.0` samples

#### Scenario: Modulation clamped

- **WHEN** base delay is `5` samples and modulation is `-10.0` samples
- **THEN** the effective read position SHALL be clamped to `0.0`, which reads the newest sample

### Requirement: DelayLine SHALL support interpolation mode switching

The `DelayLine` SHALL support switching between `Linear` and `Cubic` interpolation modes. Cubic mode SHALL use 4-point
interpolation for higher quality.

#### Scenario: Cubic interpolation at fractional delay

- **WHEN** cubic mode is selected and `read(0.5)` is called with four distinct samples written
- **THEN** the result SHALL use 4-point Catmull-Rom interpolation: 0.5625 for samples [0,0,1,0]

#### Scenario: Cubic interpolation next to the newest sample

- **WHEN** cubic mode reads at a delay below one sample, where no newer neighbour exists
- **THEN** the newest sample SHALL stand in for it, and the oldest stored sample SHALL NOT be heard
