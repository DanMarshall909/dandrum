## Purpose

Lets logic outside the audio thread play in time: it hands over notes and control changes ahead of the playhead, and
the scheduler makes each happen on its exact frame.

## ADDED Requirements

### Requirement: A transport in beats
The scheduler SHALL have a tempo of 20 to 300 beats per minute, Play, Stop and a position in beats. Play SHALL start from beat 0. The position SHALL follow from the frames rendered and the tempo, and SHALL be the same whatever the block size. A tempo change SHALL take effect from the frame it is made on.

#### Scenario: The position follows the frames
- **WHEN** Play is pressed at 120 beats per minute and 48,000 frames are rendered at 48 kHz
- **THEN** the position is 2 beats

#### Scenario: A tempo change while playing
- **WHEN** the tempo changes from 120 to 60 after 48,000 frames and another 48,000 frames are rendered
- **THEN** the position is 3 beats

#### Scenario: A tempo that does not divide evenly
- **WHEN** ten minutes are rendered at 130 beats per minute and 44.1 kHz, once in blocks of 64 and once in blocks of 511
- **THEN** the position is the same in both to the frame

### Requirement: Scheduled notes start on their frame
A note scheduled with a track, a beat, a note number, a velocity and a length in beats SHALL start on the first frame at or past its beat and end after its length, whatever the block size and whenever it was scheduled before that beat. Notes SHALL happen in order of their beats however they were handed over, each on its own track.

#### Scenario: A note ahead of the playhead
- **WHEN** a note is scheduled for beat 1 with a length of half a beat, at 120 beats per minute and 48 kHz
- **THEN** it starts at frame 24,000 and ends at frame 36,000, at block sizes of 1, 64, 511 and 4,096

#### Scenario: A beat between two frames
- **WHEN** a note is scheduled for beat 1 at 130 beats per minute and 44.1 kHz
- **THEN** it starts at frame 20,354, at every block size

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
A control change scheduled with a track, a beat, a control and a value SHALL be given to that track on the first frame at or past its beat. A change with a length in beats SHALL be a ramp that moves evenly to its value over that length. A change on the same frame as a note SHALL come before the note.

#### Scenario: A change in time
- **WHEN** a control change is scheduled for beat 1, at 120 beats per minute and 48 kHz
- **THEN** the track is given it at frame 24,000 and not before, at every block size

#### Scenario: A ramp over a bar
- **WHEN** a ramp from a control's value of 0 to 1 is scheduled for beat 0 with a length of 4 beats
- **THEN** the track is given 0.5 at beat 2 and 1 at beat 4

#### Scenario: A change with a note
- **WHEN** a control change and a note are scheduled for the same beat on one track
- **THEN** the track is given the change first

### Requirement: Waiting events are taken back
The scheduler SHALL drop the events that wait at or after a given beat, on one track or on all. A note that has started SHALL still end after its length. Events scheduled afterwards for those beats SHALL happen as usual.

#### Scenario: A bar rewritten
- **WHEN** notes wait on beats 4, 5 and 6, everything from beat 5 is taken back, and a note is scheduled for beat 5.5
- **THEN** notes start on beats 4 and 5.5 only

#### Scenario: A sounding note
- **WHEN** a note that started on beat 4 with a length of 2 is sounding and everything from beat 5 is taken back
- **THEN** the note ends on beat 6

#### Scenario: One track
- **WHEN** events wait on two tracks and one track's are taken back from beat 0
- **THEN** the other track's events all happen

### Requirement: Late and refused events are reported
An event scheduled for a beat that has passed SHALL happen in the next block and be counted as late; a late note SHALL last its whole length. The list SHALL hold a fixed number of events; a call that would exceed it SHALL take what fits and answer with how many. Events scheduled while stopped SHALL be kept for the next Play. Playing SHALL NOT allocate memory or wait on a lock.

#### Scenario: A late note
- **WHEN** a note of one beat is scheduled for beat 1 while the position is beat 2
- **THEN** it starts in the next block, ends one beat after it started, and the late count is 1

#### Scenario: A full list
- **WHEN** more events are scheduled than the list holds
- **THEN** the call answers with the number taken, and those happen

#### Scenario: Scheduled before Play
- **WHEN** a note is scheduled for beat 0 while stopped and Play is pressed
- **THEN** it starts at frame 0

### Requirement: Stop fades out
Stop SHALL drop the waiting events at once and report a level that falls evenly from 1 to 0 over half a second, with sounding notes held. Stop and Play SHALL end every ramp under way, leaving its control where it is. After the fade it SHALL end every sounding note, report that the fade is over, and set the position to 0. Play during the fade SHALL end the notes, return the level to 1 within 5 ms and start from beat 0.

#### Scenario: Stop
- **WHEN** Stop is pressed while a scheduled note sounds and others wait
- **THEN** the waiting events never happen, the level falls evenly to 0 over 24,000 frames at 48 kHz, the note then ends, the fade is reported over, and the position is 0

#### Scenario: A ramp under way
- **WHEN** Stop is pressed half way through a ramp from 0 to 1
- **THEN** the track is told on that frame that the ramp is over, and the control stays at 0.5 through the fade and the next Play

#### Scenario: Play during the fade
- **WHEN** Play is pressed 100 ms after Stop
- **THEN** the sounding notes end, the level is 1 again within 240 frames, and a note scheduled for beat 0 starts at once
