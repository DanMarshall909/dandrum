## MODIFIED Requirements

### Requirement: Loop patterns of steps

The groovebox SHALL loop a pattern of 8 tracks. Each track SHALL have its own part of 1 step to 64 bars, where a step is a sixteenth note and holds up to 8 notes. The length of a bar SHALL follow the project's time signature. There SHALL be 16 patterns, and one chosen while playing SHALL start when the current one ends.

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

#### Scenario: An eight-bar part
- **WHEN** a part of eight bars of four beats has a note on its first step and plays at 120 beats per minute
- **THEN** that note starts every 16 seconds

## ADDED Requirements

### Requirement: Time signatures

A project SHALL have a time signature of 1 to 16 beats in a bar, where a beat is a quarter or an eighth note. It SHALL be 4/4 unless set. Eighth-note beats SHALL be in groups of two or three: threes where the beats divide by three, otherwise twos with one three at the end, unless the project gives its own groups. The metronome SHALL click on each quarter-note beat or each group, and higher on the first of a bar. The time signature SHALL be changed only while the loop is stopped.

#### Scenario: Three beats in a bar
- **WHEN** the time signature is 3/4 and the metronome is on
- **THEN** every third click is the higher one, starting with the first

#### Scenario: Six eighths
- **WHEN** the time signature is 6/8
- **THEN** a bar is 12 steps long and has two clicks, on its first and fourth eighth

#### Scenario: Seven eighths
- **WHEN** the time signature is 7/8 and no groups are given
- **THEN** a bar is 14 steps long and clicks on its first, third and fifth eighth

#### Scenario: Groups of one's own
- **WHEN** the time signature is 7/8 with the groups 3, 2 and 2
- **THEN** a bar clicks on its first, fourth and sixth eighth

#### Scenario: Groups that do not fit
- **WHEN** a file gives 7/8 with groups that add up to 8
- **THEN** it is refused with a message naming the groups

#### Scenario: A project from before
- **WHEN** a project without a time signature is opened
- **THEN** it is in 4/4 and plays as before

#### Scenario: A part against the bar
- **WHEN** the time signature is 4/4 and one track's part is three beats long
- **THEN** that part starts again every three beats while the others follow the bar
