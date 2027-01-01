## Purpose

Lets logic outside the audio thread play in time: it hands over notes and control changes ahead of the playhead, and
the scheduler makes each happen on its exact frame.

## ADDED Requirements

### Requirement: A transport in beats
The scheduler SHALL have a tempo of 20 to 300 beats per minute, Play, Stop and a position in beats. Play SHALL start from beat 0. The position SHALL advance by the frames rendered and the tempo, whatever the block size.

#### Scenario: The position follows the frames
- **WHEN** Play is pressed at 120 beats per minute and 48,000 frames are rendered at 48 kHz
- **THEN** the position is 2 beats

#### Scenario: A tempo change while playing
- **WHEN** the tempo changes from 120 to 60 at beat 2 and another 48,000 frames are rendered
- **THEN** the position is 3 beats

### Requirement: Scheduled notes start on their frame
A note scheduled with a track, a beat, a note number, a velocity and a length in beats SHALL start on the frame its beat falls on and end after its length, whatever the block size and whenever it was scheduled before that beat. Notes SHALL play in order of their beats however they were handed over, each on its own track.

#### Scenario: A note ahead of the playhead
- **WHEN** a note is scheduled for beat 1 with a length of half a beat, at 120 beats per minute and 48 kHz
- **THEN** it starts at frame 24,000 and ends at frame 36,000, at block sizes of 1, 64, 511 and 4,096

#### Scenario: Handed over out of order
- **WHEN** notes for beats 3, 1 and 2 are scheduled in that order before beat 1
- **THEN** they start at beats 1, 2 and 3

#### Scenario: The same pitch again
- **WHEN** a note is scheduled to start while an earlier one of the same pitch still sounds on the same track
- **THEN** the earlier one ends before the later one starts

#### Scenario: Two tracks
- **WHEN** the same note is scheduled for beat 1 on track 1 and for beat 2 on track 2
- **THEN** each track starts only its own note, on its frame

### Requirement: Scheduled control changes happen on their frame
A control change scheduled with a track, a beat, the name of one of that track's controls and a value SHALL set that control on the frame its beat falls on. A change at the same beat as a note SHALL come first. A name the track does not have or a value outside the control's range SHALL be refused with a message naming it.

#### Scenario: A change in time
- **WHEN** a control is scheduled to change at beat 1, at 120 beats per minute and 48 kHz
- **THEN** it has its old value up to frame 23,999 and the new value from frame 24,000

#### Scenario: A change with a note
- **WHEN** a control change and a note are scheduled for the same beat on one track
- **THEN** the note starts with the new value

#### Scenario: An unknown control
- **WHEN** a change is scheduled for a control the track's patch does not have
- **THEN** it is refused with a message naming the control and the track, and nothing is scheduled

### Requirement: Late and refused events are reported
An event scheduled for a beat that has passed SHALL happen in the next block and be counted as late. The list SHALL hold a fixed number of events; a call that would exceed it SHALL take what fits and answer with how many it took. Events scheduled while stopped SHALL be kept for the next Play. Playing SHALL NOT allocate memory or wait on a lock.

#### Scenario: A late note
- **WHEN** a note is scheduled for beat 1 while the position is beat 2
- **THEN** it starts in the next block and the late count is 1

#### Scenario: A full list
- **WHEN** more events are scheduled than the list holds
- **THEN** the call answers with the number taken, and those happen

#### Scenario: Scheduled before Play
- **WHEN** a note is scheduled for beat 0 while stopped and Play is pressed
- **THEN** it starts at frame 0

### Requirement: Stop fades out
Stop SHALL empty the list of scheduled events at once, fade the output evenly to silence over half a second with sounding notes held, then end every sounding note, return to full level and set the position to 0. Controls SHALL keep their last values. Play during the fade SHALL end the notes and start at full level at once.

#### Scenario: Stop
- **WHEN** Stop is pressed while a scheduled note sounds and others wait
- **THEN** the waiting events never happen, the output falls evenly to silence over 24,000 frames at 48 kHz, the note then ends, and the position is 0

#### Scenario: Play during the fade
- **WHEN** Play is pressed 100 ms after Stop
- **THEN** the sounding notes end, and a note scheduled for beat 0 starts at once at full level
