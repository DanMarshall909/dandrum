## MODIFIED Requirements

### Requirement: Note-to-control module

The engine SHALL provide a `note_to_control` module that converts note events into frequency, pitch ratio/CV,
gate/trigger, and velocity control outputs. Frequency, pitch ratio and velocity SHALL keep the value of the last note
after its note-off, so that a release sounds at the note's pitch and level.

#### Scenario: Note-to-control module in registry

- **WHEN** the built-in module registry is queried for `note_to_control`
- **THEN** it SHALL report an event input port and documented control output ports for frequency, pitch ratio/CV,
  gate/trigger, and normalized velocity

#### Scenario: A release keeps its note

- **WHEN** note 81 at velocity 127 receives its note-off
- **THEN** frequency SHALL stay at 880 Hz and velocity at 1.0 until the next note, and slide SHALL read 0

#### Scenario: No note has played

- **WHEN** no note has arrived since preparation or reset
- **THEN** frequency, pitch ratio, velocity and slide SHALL read 0
