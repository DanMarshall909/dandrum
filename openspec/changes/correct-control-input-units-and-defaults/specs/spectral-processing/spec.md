## ADDED Requirements

### Requirement: The spectral gate threshold is a level in decibels

`spectral_processor.threshold` SHALL be a control input in decibels with a range of −100 to 0 and a
default of −40. In `gate` mode the module SHALL silence every frequency bin whose magnitude is
below the threshold as delivered, after clamping to that range.

#### Scenario: An unconnected threshold gates at −40 dB

- **WHEN** a `spectral_processor` in `gate` mode with no cable into `threshold` receives a constant
  signal whose every bin magnitude is below −40 dB
- **THEN** the output SHALL be silent

#### Scenario: A threshold below the signal lets it through

- **WHEN** the same module receives the same signal with `threshold` at −100 dB
- **THEN** the output after the module's latency SHALL equal the signal resynthesised unchanged

#### Scenario: A threshold above the range reads as 0 dB

- **WHEN** `threshold` receives `40` and the signal's non-zero bins have magnitudes above 0 dB
- **THEN** the output after the module's latency SHALL equal the signal resynthesised unchanged
