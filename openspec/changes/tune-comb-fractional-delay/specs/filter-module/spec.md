## MODIFIED Requirements

### Requirement: Comb filter produces periodic notches or peaks

The comb algorithm SHALL place its peaks at the whole multiples of its comb frequency, the reciprocal of its delay
time, in both feedforward and feedback modes. A feedforward comb SHALL place its notches midway between those peaks,
and a feedback comb its troughs.

#### Scenario: Feedforward comb produces notches

- **WHEN** a feedforward comb at 48 kHz with a delay of 96 samples (2 ms, a comb frequency of 500 Hz) and gain 0.7 is
  measured by its impulse response
- **THEN** its level SHALL be +4.61 dB at 500 Hz and 1000 Hz, and −10.46 dB at 250 Hz and 750 Hz

#### Scenario: Feedback comb produces peaks

- **WHEN** a feedback comb at 48 kHz with a delay of 96 samples and gain 0.7 is measured by its impulse response
- **THEN** its level SHALL be +10.46 dB at 500 Hz and 1000 Hz, and −4.61 dB at 250 Hz and 750 Hz

### Requirement: Comb cutoff sets the comb frequency

The comb algorithm SHALL read `cutoff` through the same control-to-frequency curve as the other filter algorithms and
SHALL set its delay to the sample rate divided by that frequency, in fractional samples and never less than one
sample, so that the comb sounds at that frequency. Raising `cutoff` SHALL raise the pitch of the comb.

#### Scenario: Cutoff control maps to the shared frequency curve

- **WHEN** a comb filter at 48 kHz receives `cutoff` 0.5
- **THEN** its delay SHALL be 120 samples, the period of 400 Hz

#### Scenario: Raising cutoff shortens the delay

- **WHEN** a comb filter at 48 kHz receives `cutoff` 0.0 and then `cutoff` 1.0
- **THEN** its delay SHALL be 2400 samples and then 6 samples

#### Scenario: A period between whole samples is kept

- **WHEN** a comb filter at 44 kHz receives `cutoff` 1.0, which is 8 kHz
- **THEN** its delay SHALL be 5.5 samples

#### Scenario: A comb between whole samples plays in tune

- **WHEN** a feedback comb at 44.1 kHz with a delay of 14.7 samples, the period of 3 kHz, and gain 0.99 is measured by
  its impulse response
- **THEN** its level at 3 kHz SHALL be 30.6 dB within 0.5 dB
- **AND** SHALL be more than 10 dB above its level at 2940 Hz, the frequency of a 15-sample delay

### Requirement: Comb delay is exact and survives changes

The comb algorithm SHALL delay by its delay length, exactly for a whole-sample delay. A delay between whole samples
SHALL be read by linear interpolation of the two samples either side of it, so that a feedback comb stays bounded
however fast its delay moves. A delay that is not a number SHALL become the shortest delay. Changing the delay while
audio is held SHALL keep held samples in order, SHALL keep samples the new delay can still reach, and SHALL NOT
allocate.

#### Scenario: An impulse returns after exactly the delay

- **WHEN** a feedback comb with a 4-sample delay and gain 0.5 receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 1.0 at frame 4 and 0.5 at frame 8, and 0.0 on every other frame up to frame 8

#### Scenario: A half-sample delay splits an impulse over two frames

- **WHEN** a feedback comb with a 5.5-sample delay and gain 0.0 receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 0.5 at frame 5 and 0.5 at frame 6, and 0.0 on every other frame

#### Scenario: A quarter-sample delay weighs the nearer frame more

- **WHEN** a feedback comb with a 1.25-sample delay and gain 0.0 receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 0.75 at frame 1 and 0.25 at frame 2, and 0.0 on every other frame

#### Scenario: Feedback between whole samples stays within the whole-sample level

- **WHEN** a feedback comb at gain 0.99 with a delay of 1.5, 1.999, 2.0001, 2.5, 5.25, 5.5 or 17.9 samples receives a
  constant 1.0, or 1.0 and −1.0 on alternate frames, for 20000 frames
- **THEN** its output SHALL never exceed 100 in magnitude, the level a constant input settles at

#### Scenario: Feedback stays bounded while the cutoff is modulated

- **WHEN** a feedback comb at 48 kHz with `resonance` 1.0 has its `cutoff` switched between 0.85 and 0.87 on every
  frame while it receives 2000 frames of 1.0 and −1.0 followed by silence, for 20000 frames
- **THEN** its output SHALL never exceed 100 in magnitude

#### Scenario: A delay that is not a number becomes the shortest delay

- **WHEN** a feedback comb with gain 0.0 whose delay is set to NaN receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 1.0 at frame 1 and 0.0 on the frames either side

#### Scenario: Lengthening the delay mid-stream keeps held samples in order

- **WHEN** a feedback comb with a 2-sample delay and gain 0.0 has received 1.0 at frame 0 and -0.5 at frame 1, and its delay is then set to 4 samples before four frames of silence
- **THEN** it SHALL output 1.0 at frame 4 and -0.5 at frame 5, and 0.0 on frames 2 and 3

#### Scenario: Delay changes do not allocate

- **WHEN** a prepared comb filter's `cutoff` moves across its whole range while rendering
- **THEN** rendering SHALL perform zero memory allocations
