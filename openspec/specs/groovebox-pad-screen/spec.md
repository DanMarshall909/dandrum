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

A screen SHALL see and command the groovebox only through JSON messages. The groovebox SHALL send a state message with a version number, the selected track, whether it is playing and whether it is recording, whenever one of those changes and when a screen asks. A screen SHALL send note messages with a key, a velocity and whether the note starts or ends. The groovebox SHALL ignore a message it cannot read or whose values are out of range, and nothing SHALL sound.

#### Scenario: State reaches the screen
- **WHEN** another track is selected
- **THEN** the screen receives a state message naming that track

#### Scenario: A message that makes no sense
- **WHEN** a screen sends a note with key 200, or text that is not JSON
- **THEN** no note starts

#### Scenario: A build without a browser
- **WHEN** the groovebox is built without a browser component
- **THEN** it has no Pads button and everything else works as before

### Requirement: A browser preview of the pads

The pad screen SHALL run in an ordinary browser without the groovebox, silently, showing the pads and which are pressed.

#### Scenario: Previewing the pads
- **WHEN** the page is opened without a groovebox behind it
- **THEN** the pads are shown, respond to presses, and say that the preview is silent
