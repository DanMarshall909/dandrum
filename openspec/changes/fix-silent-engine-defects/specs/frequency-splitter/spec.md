## MODIFIED Requirements

### Requirement: Frequency splitter splits audio into configurable bands

The system SHALL include a `frequency_splitter` built-in module type that divides a mono audio signal into separate
frequency bands using Linkwitz-Riley crossover filters. The splitter SHALL support 2-band (low/high) and 3-band (
low/mid/high) configurations via a `bands` parameter.

#### Scenario: 2-band splitter produces low and high outputs

- **WHEN** a `frequency_splitter` is configured with `bands: 2` and `crossover_hz: 1000`
- **THEN** it SHALL expose two audio output ports `low` and `high`

#### Scenario: 3-band splitter produces low, mid, and high outputs

- **WHEN** a `frequency_splitter` is configured with `bands: 3`, `crossover_hz_low: 200`, and `crossover_hz_high: 4000`
- **THEN** it SHALL expose three audio output ports `low`, `mid`, and `high`

#### Scenario: Summed splitter bands reconstruct the original signal

- **WHEN** summing the `low` and `high` outputs of a 2-band splitter driven by any audio signal
- **THEN** the summed output SHALL be within 1 dB RMS of the original signal
- **WHEN** summing all three bands of a 3-band splitter
- **THEN** the summed output SHALL be within 1 dB RMS of the original signal

#### Scenario: Split-and-reconstruct preserves waveform shape

- **WHEN** a simple sinusoidal signal is split through a 2-band crossover and the bands are summed back together
- **THEN** the reconstructed waveform SHALL have a correlation of at least 0.99 with the original input signal

#### Scenario: Crossover transition region sums flat

- **WHEN** measuring the magnitude response of each band of a 2-band splitter at `crossover_hz: 1000`
- **THEN** at 1000 Hz each band SHALL be at −6 dB relative to its passband, half the amplitude, and because the bands are in
  phase their sum SHALL be at 0 dB
