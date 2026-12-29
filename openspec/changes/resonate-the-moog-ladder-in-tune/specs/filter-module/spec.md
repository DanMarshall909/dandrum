## MODIFIED Requirements

### Requirement: Moog ladder filter produces resonant 4-pole low-pass

The Moog ladder algorithm SHALL be a four-pole low-pass that solves its feedback within each sample. Its level at the
cutoff SHALL depend on `resonance` and not on `cutoff`. From a `resonance` of about 0.95 it SHALL sustain an
oscillation at its cutoff once a sound has started it, at a level its saturation sets. The cutoff SHALL stop at 0.49 of
the sample rate. Low frequencies lose level as `resonance` rises, as in the analogue ladder.

#### Scenario: Moog resonance emphasizes cutoff

- **WHEN** a quiet sound passes a Moog filter with its cutoff at 400 Hz, 2 kHz or 12 kHz
- **THEN** the level at the cutoff SHALL be -12.0, -5.6 or 13.2 dB at a `resonance` of 0, 0.5 or 0.9

#### Scenario: Moog filter has 24 dB/oct rolloff

- **WHEN** a Moog filter with `cutoff` at 0.1 and `resonance` at 0.0 is measured via impulse response
- **THEN** the rolloff above cutoff SHALL be at least 18 dB/octave (4-pole characteristic)

#### Scenario: Moog self-oscillates at high resonance

- **WHEN** an impulse passes a Moog filter with `resonance` at 0.98 or 1 and a cutoff from 200 Hz to 16 kHz, and no
  further input follows
- **THEN** the output SHALL settle to a sustained oscillation within 1 cent of the cutoff

#### Scenario: A silent Moog filter stays silent

- **WHEN** a Moog filter with `resonance` at 1 has received nothing but silence
- **THEN** its output SHALL be silence

#### Scenario: A Moog filter does not ring near the Nyquist frequency

- **WHEN** an impulse passes a Moog filter at 22.05, 44.1, 48 or 96 kHz, at any `cutoff` and a `resonance` up to 0.9
- **THEN** it SHALL NOT leave a sustained oscillation near the Nyquist frequency

#### Scenario: A Moog filter stays bounded while its settings jump

- **WHEN** `cutoff` and `resonance` jump to random values with every sample of an input four times full scale
- **THEN** the output SHALL stay below 8, twice the peak of the input

#### Scenario: A falling Moog cutoff releases no burst

- **WHEN** `cutoff` falls from 1.2 to between 0 and 0.5 in one step at 48 kHz, with silence or a full-scale saw as input
- **THEN** the peak after the step SHALL stay below 1.5 times the louder of the levels before it and after it settles
