## MODIFIED Requirements

### Requirement: Moog ladder filter produces resonant 4-pole low-pass

The Moog ladder algorithm SHALL provide a resonant four-pole low-pass response with high-resonance self-oscillation
behavior.

A digital ladder cannot follow its cutoff past a sixth of the sample rate. From there upwards it SHALL be fully open: level at resonance 0, and free of ringing near the Nyquist frequency at any resonance. Feedback SHALL be limited just below that point, where it would otherwise ring at the Nyquist frequency.

#### Scenario: Moog resonance emphasizes cutoff

- **WHEN** a Moog filter with `cutoff` at 0.15 has `resonance` at 0.8
- **THEN** the magnitude at cutoff SHALL be at least 3 dB higher than with `resonance` at 0.0

#### Scenario: Moog filter has 24 dB/oct rolloff

- **WHEN** a Moog filter with `cutoff` at 0.1 and `resonance` at 0.0 is measured via impulse response
- **THEN** the rolloff above cutoff SHALL be at least 18 dB/octave (4-pole characteristic)

#### Scenario: Moog self-oscillates at high resonance

- **WHEN** a Moog filter with `resonance` at 0.98 and no audio input is processed
- **THEN** the output SHALL contain a sustained oscillation at the cutoff frequency

#### Scenario: A fully open Moog filter passes its input

- **WHEN** a Moog filter at 48 kHz with `resonance` 0 has `cutoff` at a sixth of the sample rate or 1.0
- **THEN** quiet sines from 1 kHz to 19 kHz SHALL pass within 0.1 dB

#### Scenario: A Moog filter does not ring near the Nyquist frequency

- **WHEN** an impulse passes a Moog filter at 22.05, 44.1, 48 or 96 kHz, at any `cutoff` up to 1.15 and any `resonance`
- **THEN** it SHALL NOT leave a sustained oscillation near the Nyquist frequency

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

The filter's `cutoff` control SHALL map 0..1 to 20 Hz..20 kHz, evenly in pitch, for every algorithm. An algorithm that cannot reach a frequency at the current sample rate SHALL use the highest it can. An unset `cutoff` SHALL give 400 Hz.

#### Scenario: The control's ends and thirds are decades

- **WHEN** a filter receives `cutoff` 0, 1/3, 2/3 and 1
- **THEN** its algorithm SHALL be asked for 20 Hz, 200 Hz, 2 kHz and 20 kHz

#### Scenario: An unset cutoff is 400 Hz

- **WHEN** an impulse passes a comb filter at a sample rate of 4 kHz whose `cutoff` is unset
- **THEN** it SHALL return after 10 samples, the period of 400 Hz
