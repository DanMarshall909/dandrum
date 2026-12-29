## MODIFIED Requirements

### Requirement: Filter has algorithm-adaptive control ports

The filter module SHALL expose `audio_in` (Audio), `cutoff` (Control), `resonance` (Control), and `gain` (Control) input
ports. Port interpretation depends on algorithm. `cutoff` SHALL declare the range 0 to 1.2, where 0 is 20 Hz, 1 is
20 kHz and 1.2 is about 80 kHz.

#### Scenario: Filter ports are registered in the built-in registry

- **WHEN** querying the built-in registry for the `filter` module type
- **THEN** the definition SHALL have input ports `audio_in`, `cutoff`, `resonance`, `gain` and output port `audio_out`

#### Scenario: Modulation drives cutoff beyond its range

- **WHEN** a cable into `cutoff` carries -0.25 or -100, or 1.25 or 100, with any algorithm
- **THEN** the filter SHALL render exactly as it does with `cutoff` at 0, or at 1.2

#### Scenario: Modulation takes cutoff past 20 kHz

- **WHEN** a cable at 768 kHz carries 1.0, 1.1 or 1.2 into the `cutoff` of a feedforward comb
- **THEN** its echo SHALL arrive 38, 19 or 9 frames late, one period of 20, 39.9 or 79.6 kHz

#### Scenario: Cutoff modulation routes through the cutoff port

- **WHEN** an LFO output is connected to a filter's `cutoff` input
- **THEN** graph validation SHALL accept the route as compatible Control-to-Control
