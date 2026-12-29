## MODIFIED Requirements

### Requirement: Crossover frequency response can be verified via FFT

The system SHALL provide a test helper that computes the frequency response of each splitter band via impulse response
analysis.

#### Scenario: 2-band crossover low and high passband sum is flat

- **WHEN** computing FFT magnitude responses of both bands of a 2-band splitter with crossover at 1000 Hz
- **THEN** the summed magnitude at the crossover frequency SHALL be within 1 dB of the passband magnitude, and each band
  SHALL be within 1 dB of −6 dB at the crossover
