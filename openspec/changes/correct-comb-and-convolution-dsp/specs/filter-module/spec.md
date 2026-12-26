## ADDED Requirements

### Requirement: Comb cutoff sets the comb frequency

The comb algorithm SHALL read `cutoff` through the same control-to-frequency curve as the other filter algorithms and SHALL set its delay to the sample rate divided by that frequency, rounded to whole samples and never less than one. Raising `cutoff` SHALL raise the pitch of the comb.

#### Scenario: Cutoff control maps to the shared frequency curve

- **WHEN** a comb filter at 48 kHz receives `cutoff` 0.5
- **THEN** its delay SHALL be 120 samples, the period of 400 Hz

#### Scenario: Raising cutoff shortens the delay

- **WHEN** a comb filter at 48 kHz receives `cutoff` 0.0 and then `cutoff` 1.0
- **THEN** its delay SHALL be 2400 samples and then 6 samples

### Requirement: Comb delay is exact and survives changes

The comb algorithm SHALL delay by exactly its delay length in samples. Changing the delay while audio is held SHALL keep the held samples in their original order, SHALL NOT discard samples that the new delay can still reach, and SHALL NOT allocate memory.

#### Scenario: An impulse returns after exactly the delay

- **WHEN** a feedback comb with a 4-sample delay and gain 0.5 receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 1.0 at frame 4 and 0.5 at frame 8, and 0.0 on every other frame up to frame 8

#### Scenario: Lengthening the delay mid-stream keeps held samples in order

- **WHEN** a feedback comb with a 2-sample delay and gain 0.0 has received 1.0 at frame 0 and -0.5 at frame 1, and its delay is then set to 4 samples before four frames of silence
- **THEN** it SHALL output 1.0 at frame 4 and -0.5 at frame 5, and 0.0 on frames 2 and 3

#### Scenario: Delay changes do not allocate

- **WHEN** a prepared comb filter's `cutoff` moves across its whole range while rendering
- **THEN** rendering SHALL perform zero memory allocations
