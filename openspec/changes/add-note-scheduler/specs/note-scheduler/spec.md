## Purpose

Lets logic outside the audio thread, such as a page, play notes in time: it hands notes over ahead of the playhead
and the scheduler starts each on its exact frame.

## ADDED Requirements

### Requirement: A transport in beats
An app SHALL have a transport with a tempo of 20 to 300 beats per minute, Play, Stop and a position in beats. Play SHALL start from beat 0. The position SHALL advance by the frames rendered and the tempo, whatever the block size. Stop SHALL empty the list of scheduled notes, fade what sounds to silence over half a second, then end every sounding note and return to full level.

#### Scenario: The position follows the frames
- **WHEN** Play is pressed at 120 beats per minute and 48,000 frames are rendered at 48 kHz
- **THEN** the position is 2 beats

#### Scenario: A tempo change while playing
- **WHEN** the tempo changes from 120 to 60 at beat 2 and another 48,000 frames are rendered
- **THEN** the position is 3 beats

#### Scenario: Stop
- **WHEN** Stop is pressed while a scheduled note sounds and others wait
- **THEN** the waiting notes never play, the output falls evenly to silence over 24,000 frames at 48 kHz, the note then ends, and the position is 0

#### Scenario: Play during the fade
- **WHEN** Play is pressed 100 ms after Stop
- **THEN** the sounding notes end, and a note scheduled for beat 0 starts at once at full level

### Requirement: Scheduled notes start on their frame
A note scheduled with a beat, a note number, a velocity and a length in beats SHALL start on the frame its beat falls on and end after its length, whatever the block size and whenever it was scheduled before that beat. Notes SHALL play in order of their beats however they were handed over.

#### Scenario: A note ahead of the playhead
- **WHEN** a note is scheduled for beat 1 with a length of half a beat, at 120 beats per minute and 48 kHz
- **THEN** it starts at frame 24,000 and ends at frame 36,000, at block sizes of 1, 64, 511 and 4,096

#### Scenario: Handed over out of order
- **WHEN** notes for beats 3, 1 and 2 are scheduled in that order before beat 1
- **THEN** they start at beats 1, 2 and 3

#### Scenario: The same pitch again
- **WHEN** a note is scheduled to start while an earlier one of the same pitch still sounds
- **THEN** the earlier one ends before the later one starts

### Requirement: Late and refused notes are reported
A note scheduled for a beat that has passed SHALL start in the next block and be counted as late. The list SHALL hold a fixed number of notes; a call that would exceed it SHALL take what fits, refuse the rest, and say how many it took. Scheduling while stopped SHALL keep the notes for the next Play. Playing SHALL NOT allocate memory or wait on a lock.

#### Scenario: A late note
- **WHEN** a note is scheduled for beat 1 while the position is beat 2
- **THEN** it starts in the next block and the late count is 1

#### Scenario: A full list
- **WHEN** more notes are scheduled than the list holds
- **THEN** the call answers with the number taken, and those play

#### Scenario: Scheduled before Play
- **WHEN** a note is scheduled for beat 0 while stopped and Play is pressed
- **THEN** it starts at frame 0

### Requirement: Screen calls for the transport
An app's screen SHALL have built-in calls to play, stop, set the tempo, read the transport, schedule notes and clear scheduled notes, and an event when the transport changes, sent also about 30 times a second while playing. They SHALL be declared and generated as the other built-in calls are, and SHALL refuse values out of range with a message naming the value.

#### Scenario: A page plays a note in time
- **WHEN** a page calls `play` and schedules a note for beat 1 in the running app
- **THEN** the app's patch sounds that note from the frame of beat 1

#### Scenario: A page follows the position
- **WHEN** the app plays
- **THEN** the page receives `transportChanged` with the tempo, the position, whether it is playing and the late count

#### Scenario: A value out of range
- **WHEN** a page schedules a note with a note number of 128
- **THEN** the call is refused with a message naming the note number, and nothing is scheduled

### Requirement: A page keeps notes ahead of the playhead
The generated page client SHALL include a helper that asks the page for the notes of each span of beats not yet scheduled, a set number of beats ahead of the position, so that a page states what plays in a span and sets no timers. A page that stops answering SHALL leave the notes it has scheduled playing.

#### Scenario: A looping bar
- **WHEN** a page gives the helper a function that returns one note on each beat of any span
- **THEN** a note starts on every beat for as long as the app plays, each on its frame

#### Scenario: A page that stalls
- **WHEN** the page does nothing for half a bar while a bar is scheduled ahead
- **THEN** every note in that half bar starts on its frame and the late count is 0
