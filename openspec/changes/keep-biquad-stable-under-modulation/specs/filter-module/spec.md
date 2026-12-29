## ADDED Requirements

### Requirement: A biquad stays bounded while its settings change

The biquad SHALL keep the frequency response of its static settings. Its output SHALL stay bounded when `cutoff`, `resonance` and `gain` change on any frame and by any amount, and ringing from a high resonance SHALL NOT burst out when `resonance` falls in the high-pass and peaking modes. The low-pass mode SHALL keep its resonance while `resonance` is modulated.

#### Scenario: Cutoff jumps between the ends of its range

- **WHEN** full-scale noise passes a biquad at 44.1 kHz whose `cutoff` jumps between 0.0 and 1.0 every 110 frames for one second, in every mode, at a Q of 0.1, 0.707 and 10
- **THEN** its output SHALL never exceed 500 in magnitude

#### Scenario: Resonance falls under a ringing filter

- **WHEN** `resonance` falls from 1.0 to 0.0, from 1.0 to 0.1 or from 0.9 to 0.3, at once or over 20 or 100 ms, in every mode at a cutoff of 100 Hz, with a full-scale sine at 0, 0.1, 1 or 4 times the cutoff
- **THEN** the output SHALL never exceed 1.5 times the highest gain the mode has at a `resonance` of 1.0

#### Scenario: Resonance falls under a constant input

- **WHEN** `resonance` falls from 1.0 to 0.0 in high-pass mode after a constant 1.0 has settled
- **THEN** the output SHALL stay silent to within 0.000001

#### Scenario: A low-pass keeps its resonance while it is modulated

- **WHEN** `resonance` sweeps its full range at 20 Hz in low-pass mode, with a full-scale sine at the cutoff of 100 Hz
- **THEN** the output level SHALL be within 5 % of a direct-form biquad's under the same sweep

#### Scenario: Every setting moves at random

- **WHEN** full-scale noise passes a biquad for ten seconds while `cutoff`, `resonance` and `gain` take random values every 1, 7, 110 or 2000 frames
- **THEN** its output SHALL never exceed 50 in magnitude
