## ADDED Requirements

### Requirement: Non-finite filter inputs do not enter the filter state

A `filter` SHALL read a non-finite audio sample as 0.0, and a non-finite `cutoff`, `resonance` or `gain` as the declared default of that input, on that frame only, for every algorithm.

#### Scenario: One broken audio sample is heard as silence

- **WHEN** one NaN or infinite audio sample enters a biquad, Moog or comb filter
- **THEN** the render SHALL equal the one with 0.0 in its place

#### Scenario: A broken control value reads as the default

- **WHEN** one NaN or infinite value enters `cutoff`, `resonance` or `gain`
- **THEN** the render SHALL equal the one with that input's default in its place
