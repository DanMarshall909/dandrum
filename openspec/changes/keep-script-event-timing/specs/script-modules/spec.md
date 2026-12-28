## ADDED Requirements

### Requirement: Script events keep their position in the block

Each event a script reads SHALL carry `offset`, its frame within the block, and SHALL come in time order across all input ports. An emitted event SHALL be placed at its `offset`. In a patch with a `poly` module the engine splits a block at each MIDI note, and each part is a block of its own to the script.

#### Scenario: A routed note keeps its frame at any block size

- **WHEN** a script passes on a note that arrives at frame 21, rendered in blocks of 4, 8 and 64 frames, in patches with and without a `poly` module
- **THEN** the note SHALL reach the next module at frame 21 every time

#### Scenario: Events from several ports arrive in time order

- **WHEN** a script reads notes at frames 3 and 1 from two input ports
- **THEN** the note at frame 1 SHALL come first in `ctx.events`

#### Scenario: A script moves an event within the block

- **WHEN** a script changes an event's `offset` before emitting it
- **THEN** the event SHALL be placed at that frame, or at the block's first or last frame if it lies outside the block

#### Scenario: Events emitted out of order take effect in time order

- **WHEN** a script emits a note-off at frame 9 and then the matching note-on at frame 2 to a `poly` module
- **THEN** the voice SHALL be held from frame 2 up to frame 9

#### Scenario: A scripted note plays like a MIDI note

- **WHEN** a script emits notes at several frames of one block to a `poly` module, stealing a held voice
- **THEN** every voice SHALL render exactly as if the same notes had arrived by MIDI at those frames

#### Scenario: A new event without an offset starts the block

- **WHEN** a script emits an event it created without an `offset`
- **THEN** the event SHALL be placed at frame 0
