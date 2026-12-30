## ADDED Requirements

### Requirement: Drift wanders slowly at random

`drift` SHALL give a smooth random control value from -1 to 1 that heads for `rate` new values a second, or holds one at a `rate` of 0. Its static `seed` and its `variant`, rounded to a whole number, SHALL each pick another wander. The same settings SHALL always give the same values, and a new voice and a reset SHALL start over.

#### Scenario: Drift is smooth and uses its range

- **WHEN** `drift` runs through many values
- **THEN** it SHALL reach beyond 0.95 both ways, stay within 1, average about 0, and never jump

#### Scenario: Drift follows its rate

- **WHEN** `rate` is 0, 0.3 or 20
- **THEN** the value SHALL hold still, move slowly, or move at least five times further

#### Scenario: Seed and variant pick the wander

- **WHEN** two `drift` modules differ in `seed` or `variant`
- **THEN** their values SHALL be unrelated, and equal settings SHALL give equal values

#### Scenario: Drift starts over

- **WHEN** a voice is stolen or reset
- **THEN** its `drift` SHALL start from the beginning
