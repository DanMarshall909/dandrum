# studio-host Specification

## Purpose
Open a studio, a musician's own instrument kept in a folder: play its tracks, apply each saved file while it plays, show its pages, run its bindings, keep its history, and say what is missing.

## Requirements
### Requirement: A studio is a folder
A studio SHALL be a folder holding a `studio.yaml` that names its version, its title, its named tracks with a patch file each, its windows with a page each, and its script. The host SHALL open a studio given its path, play each track's patch, show each window and run the script. A studio SHALL need no build step. A mistake in `studio.yaml` SHALL be refused with what is wrong and what would be accepted.

#### Scenario: Opening a studio
- **WHEN** the host is started with the path of a studio that has two tracks and one window
- **THEN** both patches are loaded, the window shows its page, the script is running, and a note on either track gives that track's measured sound and not the other's

#### Scenario: A mistake in studio.yaml
- **WHEN** `studio.yaml` names a patch file that is not there, has an unknown key, or names two tracks alike
- **THEN** the host says which file, key or name is wrong and opens nothing

#### Scenario: A studio from a later host
- **WHEN** `studio.yaml` gives a version this host does not know
- **THEN** the host names both versions and opens nothing

#### Scenario: Copied to another place
- **WHEN** a studio folder is copied to another path on the same computer and rendered there
- **THEN** the render holds the same events and samples as the original's

### Requirement: A saved file takes effect while the studio plays
A saved change to a patch, the script, a page or `studio.yaml` SHALL be applied within one second, without a restart and without stopping the transport. Saves that land together SHALL be applied as one change. A saved patch SHALL cut only its own track's sound. A mistake in a saved file SHALL be shown in every window and the log, naming the file and the mistake, and the last version that worked SHALL play on.

#### Scenario: A patch is saved
- **WHEN** a track's patch file is saved with a changed sound while the studio plays
- **THEN** within a second that track's notes have the new sound, every note scheduled for it still starts, and the other tracks' output has no gap

#### Scenario: The script is saved
- **WHEN** the script is saved with a changed pattern while the studio plays
- **THEN** the new pattern's events start within the look-ahead, and no beat has events from both scripts or from neither

#### Scenario: A page is saved
- **WHEN** a page's source is saved with a change
- **THEN** its window shows the change and the output has no gap

#### Scenario: A track is added
- **WHEN** `studio.yaml` is saved with one more track and its patch while the studio plays
- **THEN** the new track plays what the script schedules for it, and the other tracks' output has no gap

#### Scenario: A track is removed
- **WHEN** `studio.yaml` is saved without a track that has events waiting
- **THEN** those events are dropped and the log names the track and how many

#### Scenario: A saved mistake
- **WHEN** the script is saved with a syntax error
- **THEN** every window and the log show the file and the error, and the events go on as before the save

### Requirement: Windows are views
Each window SHALL show one page. A page SHALL show only state held by the host, and SHALL send named requests that are applied when they arrive, with no promised timing. A page SHALL hold no state the music depends on. Closing, reopening or reloading a window SHALL NOT change what plays. Every open window SHALL see the same state.

#### Scenario: Closing a window
- **WHEN** a window is closed while the studio plays
- **THEN** every scheduled event still happens on its frame, and the window shows the current state when it is opened again

#### Scenario: A page shows the host's value
- **WHEN** a page asks for a control to be set and a controller then moves the same control
- **THEN** the page shows the controller's value

#### Scenario: Two windows
- **WHEN** a request sent from one window changes the published state
- **THEN** both windows show the new state

### Requirement: The transport and levels are asked for
The script and the pages SHALL be able to ask for Play, Stop, a tempo and a track's level from 0 to 1, and to read the transport, each track's level and the API's version. On Stop the host SHALL fade its whole output by the scheduler's level and then reset every track, so that nothing sounds afterwards.

#### Scenario: A page presses Play
- **WHEN** a page asks for Play
- **THEN** the transport plays from beat 0 and every window shows it playing

#### Scenario: Nothing returns after Stop
- **WHEN** Stop is pressed while a note with a long echo sounds
- **THEN** the output falls evenly to silence over half a second and stays silent

#### Scenario: A track's level
- **WHEN** the script sets a track's level to 0.5
- **THEN** that track's measured output halves and the others are unchanged

### Requirement: Realtime bindings are built from parts
`studio.yaml` SHALL bind a source (a MIDI control, a note or a key range) through optional shaping to a target (a track's control, level or mute, a note on a track, the transport, or a named value), taking effect at once, on the next beat or on the next bar. The host SHALL run a binding on the audio path without the script or a page, and SHALL then tell them the value. Any source SHALL work with any target it can drive.

#### Scenario: A filter sweep from a knob
- **WHEN** a knob bound to a track's control is turned while the script is stalled and every window is closed
- **THEN** the control follows each message in the block it arrived in

#### Scenario: Mute on the bar
- **WHEN** a pad bound as a toggle to a track's mute, on the next bar, is pressed in the middle of a bar
- **THEN** the track is silent from the first frame of the next bar and not before

#### Scenario: A pad plays a note
- **WHEN** a pad bound to a note on a track is hit hard and then softly
- **THEN** the note starts in the block of each hit, louder for the hard one

#### Scenario: A value for the script
- **WHEN** a knob bound through steps to a named value is turned to its third position
- **THEN** the script reads 3 for that value in the next span it answers, and the pages show 3

#### Scenario: The value is shown
- **WHEN** a bound knob is turned while a window is open
- **THEN** the page shows the new value, and the control changed in the block the message arrived in

### Requirement: Engine scripts are realtime logic
A script module in a track's patch SHALL run live in the host on the audio path, within the limits the engine sets for scripts, and SHALL be usable as the shaping of a binding. Its output SHALL happen in the block of its input, without the studio's script or a page. A saved change to it SHALL be applied as a saved patch is. A script that fails or exceeds its limits SHALL be reported in the log and SHALL NOT stop the sound.

#### Scenario: A chord from one pad
- **WHEN** a pad is hit on a track whose patch has a script module that turns one note into three, while the studio's script is stalled
- **THEN** three notes start in the block of the hit

#### Scenario: A script shapes a binding
- **WHEN** a knob is bound to a track's control through a script module that squares its value, and is set to half
- **THEN** the control is at a quarter of its range in the block the message arrived in

#### Scenario: A script over its limit
- **WHEN** a script module exceeds its limit for a block
- **THEN** the log names the module and the limit, and the track's other sound goes on

### Requirement: A binding that cannot work is refused
A binding that names a part the host does not have, a target its track does not have, or a source and target that cannot be joined SHALL be refused when it is read, with a message that names the binding, what is wrong and what would be accepted.

#### Scenario: A binding to a missing control
- **WHEN** `studio.yaml` binds a knob to a control its track's patch does not have
- **THEN** the studio does not open, and the message names the control, the track and the controls it has

#### Scenario: An unknown part
- **WHEN** a binding names a shaping the host does not have
- **THEN** the studio does not open, and the message lists the shapings there are

### Requirement: Devices are the host's
The host SHALL open the audio output and input, every MIDI input and the MIDI outputs a studio names. MIDI notes SHALL play the studio's live track without passing through the script, and the script SHALL be told of every MIDI message. Pages and the script SHALL be able to read the devices' names, sample rate, block size and input level, and SHALL be told when they change. What plays SHALL go on when the sound card changes. With no audio device the studio SHALL still open and say so.

#### Scenario: A key on a MIDI keyboard
- **WHEN** a key is pressed on a MIDI input while the script is stalled
- **THEN** the live track starts the note in the next block, and the script is later told the input's name and the message

#### Scenario: Reading the devices
- **WHEN** a page reads the devices of a host on a sound card at 48 kHz with one MIDI keyboard
- **THEN** the answer names the sound card, its 48,000 Hz and its block size, and the keyboard

#### Scenario: Another sound card while playing
- **WHEN** the sound card is replaced by one at another sample rate while the studio plays
- **THEN** the music goes on from the same beat at the same tempo, the script's notes that sound are struck again, every control stays where it was moved to, and a track whose samples do not have the new rate is silent and named in the log

#### Scenario: No sound card
- **WHEN** the host could open no audio device
- **THEN** the studio opens, the answer gives the reason and no device, and the windows load

### Requirement: A studio stays in its folder
The studio's calls SHALL refuse any path outside the studio's folder, naming it. The host SHALL serve a studio's pages and script only to this computer.

#### Scenario: A file outside the studio
- **WHEN** a script asks for data under a name that points above the studio's folder
- **THEN** the call is refused with a message naming the path, and no file is read or written

#### Scenario: Another computer
- **WHEN** a request for a studio's page arrives on an address other than this computer's own
- **THEN** it gets no answer

### Requirement: A studio is rendered without a sound card
The host SHALL play a studio for a given number of bars with no audio device and no display, never rendering past a beat the script has not answered. It SHALL write, into a folder that is not versioned, each track and the mix, figures for level and brightness over time, and the frame of every event. A render SHALL send no MIDI and write no data. Two renders of a studio whose script uses only the API's random numbers SHALL be the same.

#### Scenario: Checking a sequencer without ears
- **WHEN** a studio whose script plays a note on every beat is rendered for two bars at 120 beats per minute
- **THEN** the events list eight notes 24,000 frames apart at 48 kHz, and the track's level rises at each

#### Scenario: Rendered twice
- **WHEN** a studio whose script picks notes with the API's random numbers is rendered twice
- **THEN** both renders list the same events and hold the same samples

#### Scenario: Lights without a controller
- **WHEN** a studio that lights the pads of a controller is rendered with that MIDI output named
- **THEN** the render lists each message with its output, its bytes and its frame, and sends none

#### Scenario: A render leaves the studio alone
- **WHEN** a studio whose script writes data and sends MIDI on every bar is rendered
- **THEN** no data file changes, no MIDI is sent, and nothing new is waiting to be saved

#### Scenario: A studio that cannot play
- **WHEN** a studio whose script has a mistake is rendered
- **THEN** the render fails, names the file and the mistake, and writes no sound

### Requirement: The host keeps a log in the studio
The host SHALL write to a log file in the studio each change it applied, each call it refused with the reason, each late event and each error in a hook, with the time and the file or hook concerned. The log SHALL NOT be versioned and SHALL be kept to a fixed size. Every refusal, in the log and in a call's answer, SHALL say what was given and what would have been accepted.

#### Scenario: An agent finds its mistake
- **WHEN** a script schedules a change to a control its track does not have
- **THEN** the log names the control, the track and the controls that track does have

#### Scenario: A reload is recorded
- **WHEN** a saved patch is applied
- **THEN** the log names the file and that it was applied

#### Scenario: A long session
- **WHEN** more is logged than the log's size
- **THEN** the newest lines are in the log, and the log and its one older file are no larger than the limit

### Requirement: A timeline of every applied change
A studio SHALL be a git repository. The host SHALL record a snapshot of the folder when a studio opens, after each change it applies, and before and after each change it makes itself. Every snapshot SHALL be kept for good; none SHALL be rewritten, joined or dropped. Recording SHALL NOT change the studio's branch, its staging area or an unfinished merge, SHALL run no hooks and SHALL need no git identity.

#### Scenario: Going back in time
- **WHEN** five changes are applied, the studio is saved, and the snapshot after the second change is brought back
- **THEN** every file is as it was after the second change, and the timeline still holds all five snapshots and the save

#### Scenario: A change that fails
- **WHEN** a working script is replaced by one with a mistake, which is not applied
- **THEN** the snapshot from before it holds the working script and can be brought back

#### Scenario: Beside an agent's own git use
- **WHEN** changes are applied while files are staged and a merge is unfinished in the studio
- **THEN** snapshots are recorded, and the branch, the staged files and the merge are untouched

#### Scenario: Several files at once
- **WHEN** a script, a page and `studio.yaml` are saved within 300 ms
- **THEN** the timeline gains one snapshot holding all three

### Requirement: A save marks a version
Saving SHALL record a snapshot if anything has changed and mark it as a version with a git tag carrying a message, named by its date and words from the message so that no two versions share a name. The host SHALL list the versions apart from the timeline. The host SHALL NOT commit to the studio's branch, and SHALL NOT push, pull or change a remote. Without git, saving SHALL say that git is needed and the studio SHALL play on.

#### Scenario: Saving
- **WHEN** a patch and the script have changed and the studio is saved with a message
- **THEN** one new version is listed with that message, its snapshot holds both changes, and the branch is as it was

#### Scenario: Many changes, one version
- **WHEN** five changes are applied and the studio is then saved
- **THEN** the versions gain exactly one, and the timeline holds the five snapshots before it

#### Scenario: The same message twice
- **WHEN** the studio is saved twice on one day with the same message, with a change between
- **THEN** two versions are listed under different names

#### Scenario: Versions travel
- **WHEN** a version's tag is pushed to an empty repository and that repository is cloned
- **THEN** the clone holds the version and the snapshots before it

#### Scenario: No git
- **WHEN** the studio is saved on a computer without git
- **THEN** a message says that git is needed to save, and the studio plays on

### Requirement: An earlier state is brought back
The host SHALL bring back the whole studio, or one file, from any version or snapshot by writing those files into the folder as a new change, which SHALL be applied and recorded like any other. Opening a studio whose files are an unchanged older version SHALL say that a newer version exists.

#### Scenario: An earlier patch
- **WHEN** one patch is brought back from an earlier version while the studio plays
- **THEN** that track has the earlier sound, every other file is as it was, and all versions are still listed

#### Scenario: Undoing a restore
- **WHEN** the whole studio is brought back from an earlier version and then the snapshot before that restore is brought back
- **THEN** every file is as it was before the first restore

#### Scenario: A fresh clone
- **WHEN** a cloned studio whose files match its first version is opened, and a later version exists
- **THEN** the host names the later version and the files are left as they are

### Requirement: What a snapshot holds
A snapshot SHALL hold every file in the studio's folder except those its own ignore file leaves out; ignore rules from outside the studio SHALL NOT apply. When a file larger than a set size enters a snapshot, the host SHALL say so in the log and in every window, naming the file and its size.

#### Scenario: A rule from outside
- **WHEN** the person's own git settings ignore a kind of file that a studio holds
- **THEN** the studio's snapshots hold that file

#### Scenario: A large recording
- **WHEN** a file larger than the set size is saved into the studio
- **THEN** the log and every window name the file and its size, and the snapshot is still recorded

### Requirement: A file is removed from all history
The host SHALL provide one command that removes a named path from every snapshot and version, after the path is given a second time to confirm, and SHALL report how many snapshots and versions it changed. Every other file in every snapshot and version SHALL be as it was. Nothing else in the host SHALL rewrite history.

#### Scenario: A sample that may not be shared
- **WHEN** a path that is in forty snapshots and two versions is removed with the confirmation
- **THEN** no snapshot or version holds it, both versions are still listed with their messages and other files, and the report gives forty and two

#### Scenario: Not confirmed
- **WHEN** the command is run and the second path does not match the first
- **THEN** nothing changes and the message says the paths differ

#### Scenario: An older state is brought back after a file was removed from history
- **WHEN** a file is removed from all history and left in the folder, and an older version is then brought back
- **THEN** no snapshot made from then on holds that file's removed content, and the file is still in the folder

#### Scenario: New work under a name that was removed from history
- **WHEN** a song is removed from all history and its folder deleted, in either order, and a new song of that name begins with the same content and is then changed
- **THEN** a save made before the change names the file as not recorded, and every snapshot after the change holds the new song's files

#### Scenario: The file that was removed from history is still in the folder
- **WHEN** a file is removed from all history and left in the folder
- **THEN** the command says that the file is not recorded as it is, that it will be once it changes and how to keep it out then too, and the studio's own ignore file is as it was

### Requirement: A save says what changed
The host SHALL list what has changed since the last version: each changed file, its differences, and the snapshots recorded since, with their times. A save given no message SHALL be recorded with a list of the changed files. A note SHALL be addable to a version afterwards without changing that version.

#### Scenario: An agent describes the changes
- **WHEN** a patch and the script have each been changed twice since the last version and the changes are listed
- **THEN** the list names both files with their differences and four snapshots

#### Scenario: Saved from a pad
- **WHEN** the studio is saved with no message after a patch changed
- **THEN** the version's message names that patch file

#### Scenario: A note added later
- **WHEN** a note is added to an earlier version
- **THEN** the version lists with the note, and every version's identity is as it was

### Requirement: A studio holds songs
A song SHALL be a named folder of data files in the studio, holding no code and no patches. The host SHALL list the songs, make a new one, and open one at a time; it SHALL remember which is open. Opening a song while playing SHALL give the script that song's data without stopping the transport. A song SHALL be brought back from a version or snapshot without changing the instrument or any other song.

#### Scenario: Another song while playing
- **WHEN** a second song is opened while the first plays
- **THEN** the script is told, the events from then on are the second song's, and the output has no gap

#### Scenario: Opened where it was left
- **WHEN** a song's steps are changed, the host is closed and the studio is opened again
- **THEN** the same song is open and the script schedules the changed steps

#### Scenario: One song goes back
- **WHEN** one song is brought back from an earlier version after the script and another song have changed
- **THEN** that song's files are as they were in that version, and the script and the other song are as they were before the restore

#### Scenario: The instrument goes back
- **WHEN** the script and patches are brought back from an earlier version
- **THEN** every song's files are as they were before the restore

### Requirement: Data is kept in files
The script SHALL read and write named data as plain files through the host: the open song's in its folder, and the instrument's own in the studio's data folder. A write SHALL replace the whole file or leave it as it was. Data files SHALL be part of every snapshot and version. A data file saved from outside SHALL be given to the script; the script's own writes SHALL NOT be.

#### Scenario: An interrupted write
- **WHEN** a write of a data file is cut off half way
- **THEN** the file holds what it held before

#### Scenario: Edited from outside
- **WHEN** a data file of the open song is saved by another program while the studio plays
- **THEN** the script is given the new data and what it schedules next follows it

#### Scenario: The script's own write
- **WHEN** the script writes a data file
- **THEN** its changed-data hook is not called

### Requirement: The script sends MIDI
The script SHALL send a MIDI message to a named MIDI output, at once or at a beat, where it SHALL be handed to the output stamped with the time of that beat's frame. Pages and the script SHALL be able to read the outputs' names. A message for an output that is not there SHALL be reported once and SHALL NOT stop the studio.

#### Scenario: A light follows the step
- **WHEN** a script schedules a note message to an output on every beat
- **THEN** a test output receives each stamped with the time of its beat's frame

#### Scenario: An output that is not there
- **WHEN** a script sends many messages to an output that is not connected
- **THEN** one log line names the output, and the events go on

### Requirement: The host says what is missing
The host SHALL check that what a studio needs is present (git, Node at a version it accepts, its runtime's files and an audio device) and SHALL report for each whether it was found and the command that provides it. It SHALL warn of a remote that does not receive the timeline and of a folder a cloud service syncs. The check SHALL change nothing.

#### Scenario: Node is missing
- **WHEN** the check runs with Node absent from the path
- **THEN** it lists Node as missing with the command that installs it, lists what was found, and changes nothing

#### Scenario: A remote without the timeline
- **WHEN** the check runs in a studio whose remote is not set to receive the timeline
- **THEN** it says that only versions will be pushed, with the command that adds the timeline
