## ADDED Requirements

### Requirement: Play an arrangement

A project SHALL hold an arrangement of up to 64 sections, each a pattern and 1 to 64 plays. With the arrangement on, Play SHALL start at the first section, each section SHALL follow without a gap, and playing SHALL stop after the last. A pattern chosen while it plays SHALL turn the arrangement off. The panel SHALL add the selected pattern as a section, clear the arrangement, and show the playing section. The project file SHALL keep both.

#### Scenario: Sections play in order and stop
- **WHEN** the arrangement is pattern 1 twice then pattern 4 once, it is on, and Play is pressed
- **THEN** pattern 1 plays twice, pattern 4 follows without a gap and plays once, its notes end, and playing stops

#### Scenario: The musician takes over
- **WHEN** a pattern is chosen while the arrangement plays
- **THEN** the arrangement is off, and that pattern starts when the current one ends and loops

#### Scenario: Turned on while playing
- **WHEN** the arrangement is turned on while a pattern loops
- **THEN** the pattern plays to its end and the first section follows

#### Scenario: Nothing arranged
- **WHEN** the arrangement is on and has no sections, and Play is pressed
- **THEN** the selected pattern loops as it does with the arrangement off

#### Scenario: Building it on the panel
- **WHEN** pattern 2 is selected and + Song is pressed twice, then pattern 5 is selected and + Song is pressed once
- **THEN** the arrangement is pattern 2 twice then pattern 5 once, and the panel shows it

#### Scenario: Saved with the project
- **WHEN** a project with an arrangement that is on is saved and opened
- **THEN** it has the same sections and the arrangement is on

#### Scenario: A mistake in the arrangement
- **WHEN** a file gives a section a pattern of 17 or 0 plays
- **THEN** it is refused with a message naming the section and the value
