## MODIFIED Requirements

### Requirement: Comb cutoff sets the comb frequency

The comb algorithm SHALL read `cutoff` through the same control-to-frequency curve as the other filter algorithms and
SHALL set its delay to the sample rate divided by that frequency, in fractional samples and never less than one
sample, so that the comb sounds at that frequency. Raising `cutoff` SHALL raise the pitch of the comb.

#### Scenario: Cutoff control maps to the shared frequency curve

- **WHEN** a comb filter at 48 kHz receives `cutoff` 2/3
- **THEN** its delay SHALL be 24 samples, the period of 2 kHz

#### Scenario: Raising cutoff shortens the delay

- **WHEN** a comb filter at 48 kHz receives `cutoff` 0.0 and then `cutoff` 1.0
- **THEN** its delay SHALL be 2400 samples and then 2.4 samples

#### Scenario: A period between whole samples is kept

- **WHEN** a comb filter at 44 kHz receives `cutoff` 1.0, which is 20 kHz
- **THEN** its delay SHALL be 2.2 samples

#### Scenario: A comb between whole samples plays in tune

- **WHEN** a feedback comb at 44.1 kHz with a delay of 14.7 samples, the period of 3 kHz, and gain 0.99 is measured by
  its impulse response
- **THEN** its level at 3 kHz SHALL be 30.6 dB within 0.5 dB
- **AND** SHALL be more than 10 dB above its level at 2940 Hz, the frequency of a 15-sample delay

## ADDED Requirements

### Requirement: Cutoff spans the audible range

The filter's `cutoff` control SHALL map 0..1 to 20 Hz..20 kHz, evenly in pitch, for every algorithm. An unset `cutoff` SHALL give 400 Hz.

#### Scenario: The control's ends and thirds are decades

- **WHEN** a filter receives `cutoff` 0, 1/3, 2/3 and 1
- **THEN** it SHALL be set to 20 Hz, 200 Hz, 2 kHz and 20 kHz

#### Scenario: An unset cutoff is 400 Hz

- **WHEN** an impulse passes a comb filter at a sample rate of 4 kHz whose `cutoff` is unset
- **THEN** it SHALL return after 10 samples, the period of 400 Hz
