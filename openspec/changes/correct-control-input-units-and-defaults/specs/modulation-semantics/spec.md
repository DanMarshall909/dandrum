## MODIFIED Requirements

### Requirement: Built-in control inputs declare units and clamp to their range

Every built-in control input that declares a minimum or maximum SHALL also declare a unit drawn
from a fixed vocabulary, and capability discovery SHALL expose it. A finite value delivered to a
ranged input by a cable, a default or an override SHALL be clamped to the declared range before
the module reads it, during rendering, without allocation. A control input that declares no range
SHALL NOT be clamped. Unit compatibility between a source and a destination SHALL NOT be checked.

#### Scenario: Every ranged built-in control input has a unit

- **WHEN** the built-in definitions are enumerated
- **THEN** every control input that declares a minimum or maximum SHALL declare a unit from the
  fixed vocabulary, with no exception
- **AND** a failure SHALL name the definition and port that lacks one

#### Scenario: A non-finite value is not clamped

- **WHEN** `sample_player.level`, which declares `0.0` to `4.0` with a default of `1.0`, receives
  a cable carrying an infinity or NaN
- **THEN** the module SHALL read the default `1.0` and not a bound of the range, so the sample
  SHALL play at its recorded level

#### Scenario: A cable value above the declared maximum is clamped

- **WHEN** a `gain` module whose `gain` input declares a range of `-4.0` to `4.0` receives a cable
  carrying `9.0` over a constant `0.5` audio signal
- **THEN** the rendered sample SHALL equal `2.0`

#### Scenario: A cable value below the declared minimum is clamped

- **WHEN** the same `gain` input receives a cable carrying `-9.0`
- **THEN** the rendered sample SHALL equal `-2.0`

#### Scenario: Negative gain inverts polarity

- **WHEN** the same `gain` input receives a cable carrying `-1.0`
- **THEN** the rendered sample SHALL equal `-0.5`

#### Scenario: An unranged control input passes values through

- **WHEN** `control_multiply.base`, which declares no range, receives `-250.0`
- **THEN** the module SHALL read `-250.0`

#### Scenario: Clamping does not allocate during rendering

- **WHEN** a prepared instrument with out-of-range cables into ranged control inputs renders blocks
  of the prepared size
- **THEN** the render SHALL perform zero allocations

## ADDED Requirements

### Requirement: A non-finite control value reads as the declared default

A non-finite value (NaN or an infinity) delivered to a ranged built-in control input SHALL be
replaced by that input's declared default before the module reads it, during rendering, without
allocation, so that no value outside the declared range reaches a module.

#### Scenario: A non-finite gain reads as unity

- **WHEN** a `gain` module whose `gain` input defaults to `1.0` receives positive infinity,
  negative infinity or NaN over a constant `0.5` audio signal
- **THEN** the rendered sample SHALL equal `0.5`
