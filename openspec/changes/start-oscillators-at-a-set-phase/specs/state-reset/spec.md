## MODIFIED Requirements

### Requirement: Voice-scoped module state SHALL be reset on note retrigger

When a voice is allocated for a new note-on, the engine SHALL reset the stateful
per-module state of voice-scoped processors such as `filter` and
`envelope_follower` before the note is rendered, so the note does not inherit
their output history from the voice's previous note. An `oscillator` in the voice
SHALL start the note at the value of its `phase` input, 0 to 1 of a cycle and 0
by default, and read that input only then. With `phase_mode: free` its phase
SHALL instead run on across the voice's notes until the voice's `poly` or the
engine is reset. No note resets an oscillator outside a `poly`.
Modules without meaningful carried state (e.g. pure functions) SHALL be unaffected.

#### Scenario: Retriggered resonant filter starts clean

- **WHEN** a voice running a high-resonance `filter` is stolen and re-triggered by a
  new note-on
- **THEN** the filter's internal state SHALL be cleared before the new note renders,
  so the note's onset does not contain the decaying tail of the previous note

#### Scenario: A note starts an oscillator at its phase

- **WHEN** a saw `oscillator` with `phase` at 0, 0.25 or 0.75 plays a note, and a second note steals its voice
- **THEN** both notes SHALL start at -1, -0.5 or 0.5

#### Scenario: An oscillator reads its phase only when a note starts

- **WHEN** an LFO moves the `phase` of a sounding `oscillator` from 0.5
- **THEN** the note SHALL sound as it does with `phase` fixed at 0.5

#### Scenario: A free-running oscillator keeps its phase until engine reset

- **WHEN** a voice whose `oscillator` has `phase_mode: free` is stolen for a new note-on
- **THEN** its waveform SHALL continue from the current phase
- **AND** an explicit engine reset SHALL return its next onset to the value of its `phase` input

#### Scenario: Global effect tails are not reset by note activity

- **WHEN** any note-on or note-off occurs
- **THEN** global (non-voice-scoped) effects such as `reverb` and `echo` SHALL NOT be
  reset, and their tails SHALL continue uninterrupted
