## ADDED Requirements

### Requirement: Note-to-control returns to a held note

`note_to_control` SHALL sound the newest held note. When that note is released while others are held, it SHALL return to the newest of them, with that note's own velocity, `slide` at 1 and the gate still open. Releasing the last held note SHALL close the gate. A note struck again while held SHALL count once.

#### Scenario: Releases walk back through the held notes

- **WHEN** notes 69, 81 and 93 start in turn and are released newest first
- **THEN** frequency SHALL go to 880 Hz, then 440 Hz, with `slide` at 1, and only the last release SHALL close the gate

#### Scenario: Older releases change nothing

- **WHEN** an older held note is released before the newest
- **THEN** the newest SHALL sound on, and the released one SHALL NOT return

#### Scenario: A repeated note ends once

- **WHEN** a note is struck twice and released once
- **THEN** the gate SHALL close
