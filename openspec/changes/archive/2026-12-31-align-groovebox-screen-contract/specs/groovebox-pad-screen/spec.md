## MODIFIED Requirements

### Requirement: Plain messages between a screen and the groovebox

A screen SHALL see and command the groovebox only through named calls and events carrying JSON values, with the names, arguments and answers Trigger's screens use with a JUCE host. Each call SHALL be answered. A state call's answer, and a state event sent whenever the state changes, SHALL carry a version number, the selected track, and whether it is playing and recording. A call that cannot be read or is out of range SHALL be refused with the reason, and nothing SHALL sound.

#### Scenario: State reaches the screen
- **WHEN** another track is selected
- **THEN** the screen receives a state event naming that track

#### Scenario: A screen asks for the state
- **WHEN** a screen that has just loaded calls for the state
- **THEN** the answer names the selected track and says whether the groovebox is playing and recording

#### Scenario: A message that makes no sense
- **WHEN** a screen calls for a note with key 200, with a velocity above 1, or with no arguments
- **THEN** no note starts and the answer says what was wrong

#### Scenario: A build without a browser
- **WHEN** the groovebox is built without a browser component
- **THEN** it has no Pads button and everything else works as before

## ADDED Requirements

### Requirement: Notes of a quiet screen end

The groovebox SHALL end every note a screen holds when that screen has sent no note call and no heartbeat for 2 seconds, and when the screen closes. It SHALL leave notes of other pitches sounding, and SHALL refuse to start a note that is already down on the on-screen keyboard.

#### Scenario: A screen that stops answering
- **WHEN** a screen starts a note and then sends nothing for 2 seconds
- **THEN** the note ends

#### Scenario: A screen that keeps a note held
- **WHEN** a screen starts a note and sends a heartbeat every second
- **THEN** the note sounds until the screen ends it

#### Scenario: Notes the screen does not hold
- **WHEN** a key of the on-screen keyboard is held and the pad screen closes
- **THEN** the key's note still sounds

#### Scenario: A note something else holds
- **WHEN** a key of the on-screen keyboard is held and a screen calls for the same note, then for its end
- **THEN** the start is refused with the reason, and the key's note is neither struck again nor ended
