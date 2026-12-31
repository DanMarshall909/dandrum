# groovebox-pad-screen Specification

## Purpose
Defines the drum pad screen of the Dandrum Groovebox and the plain messages through which a screen sees and commands the groovebox.

## Requirements
### Requirement: Drum pads on screen

The groovebox SHALL offer a Pads window with 16 pads in a 4 by 4 grid, numbered from the bottom left. Pressing a pad SHALL start its note on the selected track and releasing it SHALL end the note, through the same path as the on-screen keyboard. The lower on a pad it is pressed, the louder the note.

#### Scenario: Hitting a pad
- **WHEN** the lowest pad is pressed and released
- **THEN** note 36 starts and ends on the selected track

#### Scenario: Hitting harder
- **WHEN** a pad is pressed near its bottom edge and again near its top edge
- **THEN** the first note has the higher velocity, and both lie between 1 and 127

#### Scenario: Recording pads
- **WHEN** record is on, the pattern plays and a pad is pressed
- **THEN** its note is stored on the step that was playing

### Requirement: Pad banks

The lowest pad SHALL start on note 36. A bank control SHALL move all 16 pads up or down by 16 notes, and SHALL refuse a move that would leave any pad outside notes 0 to 127.

#### Scenario: The next bank
- **WHEN** the bank is moved up once
- **THEN** the 16 pads play notes 52 to 67

#### Scenario: The ends of the range
- **WHEN** the bank is moved down from notes 4 to 19
- **THEN** it stays where it is

### Requirement: Pads from the computer keys

The keys `1234`, `qwer`, `asdf` and `zxcv` SHALL play the four rows of pads from the top row to the bottom row, at a fixed velocity of 100, while the Pads window has the keyboard. A held key SHALL play its note once.

#### Scenario: A key plays a pad
- **WHEN** `z` is pressed and released in the Pads window
- **THEN** the lowest pad's note starts and ends

#### Scenario: A held key
- **WHEN** a key repeats while held
- **THEN** its note starts once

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

### Requirement: A browser preview of the pads

The pad screen SHALL run in an ordinary browser without the groovebox, silently, showing the pads and which are pressed.

#### Scenario: Previewing the pads
- **WHEN** the page is opened without a groovebox behind it
- **THEN** the pads are shown, respond to presses, and say that the preview is silent
