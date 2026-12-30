## MODIFIED Requirements

### Requirement: Loop patterns of steps

The groovebox SHALL loop a pattern of 8 tracks. Each track SHALL have its own part of 1 step to 64 bars, where a step is a sixteenth note and holds up to 8 notes. A bar SHALL have 1 to 16 quarter-note beats, set for the project, and the metronome SHALL mark the first beat of each bar. There SHALL be 16 patterns, and one chosen while playing SHALL start when the current one ends.

#### Scenario: A pattern repeats in time
- **WHEN** a pattern with a note on its first step plays at 120 beats per minute
- **THEN** that note starts at frame 0 and again every 96,000 frames at 48 kHz, whatever the block size

#### Scenario: Tracks of different lengths
- **WHEN** one track has 16 steps and another has 12
- **THEN** each repeats after its own number of steps

#### Scenario: Changing pattern while playing
- **WHEN** another pattern is chosen in the middle of a loop
- **THEN** the current pattern plays to its end and the chosen one follows without a gap

#### Scenario: Swing
- **WHEN** swing is 75%
- **THEN** every second step starts half a step late

#### Scenario: Three beats in a bar
- **WHEN** the project has 3 beats in a bar and the metronome is on
- **THEN** every third beat has the higher click, starting with the first

#### Scenario: An eight-bar part
- **WHEN** a part of eight bars of four beats has a note on its first step and plays at 120 beats per minute
- **THEN** that note starts every 16 seconds
