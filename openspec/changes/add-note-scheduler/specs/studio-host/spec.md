## Purpose

A prebuilt app that opens a studio: a folder of patches, a script and pages in the musician's own space. It owns
audio, MIDI and timing, so that a studio is built and changed without compiling anything.

## ADDED Requirements

### Requirement: A studio is a folder
A studio SHALL be a folder holding a `studio.yaml` that names its version, its title, its tracks with a patch file each, its windows with a page each, and its script. The host SHALL open a studio given its path, play each track's patch, show each window and run the script. A studio SHALL need no build step and no files outside its folder except the host.

#### Scenario: Opening a studio
- **WHEN** the host is started with the path of a studio that has two tracks and one window
- **THEN** both patches are loaded, the window shows its page, the script is running, and a note on either track sounds that track's patch

#### Scenario: A mistake in studio.yaml
- **WHEN** `studio.yaml` names a patch file that is not there, or has an unknown key
- **THEN** the host says which file or key is wrong and opens nothing

#### Scenario: A studio from a later host
- **WHEN** `studio.yaml` gives a version this host does not know
- **THEN** the host names both versions and opens nothing

#### Scenario: Copied to another place
- **WHEN** a studio folder is copied to another path and opened there
- **THEN** it opens and plays the same

### Requirement: A saved file takes effect while the studio plays
A saved change to a patch, the script or a page SHALL take effect without a restart and without stopping the transport. Events already scheduled SHALL still happen. A mistake in a saved file SHALL show a message naming the file and the mistake in every window, and the last version that worked SHALL play on.

#### Scenario: A patch is saved
- **WHEN** a track's patch file is saved with a changed sound while the studio plays
- **THEN** the next notes on that track have the new sound and the other tracks are not interrupted

#### Scenario: The script is saved
- **WHEN** the script is saved with a changed pattern while the studio plays
- **THEN** the new pattern is heard within the look-ahead, and no scheduled event is lost or played twice

#### Scenario: A page is saved
- **WHEN** a page's source is saved with a change
- **THEN** its window shows the change and the music goes on

#### Scenario: A saved mistake
- **WHEN** the script is saved with a syntax error
- **THEN** every window shows the file and the error, and the studio plays on as before the save

### Requirement: Windows are views
Each window SHALL show one page. A page SHALL show only state held by the host, and SHALL send named requests that are applied when they arrive, with no promised timing. A page SHALL hold no state the music depends on. Closing, reopening or reloading a window SHALL NOT stop or change what plays. Every open window SHALL see the same state.

#### Scenario: Closing a window
- **WHEN** a window is closed while the studio plays
- **THEN** the music goes on, and the window shows the current state when it is opened again

#### Scenario: A page shows the host's value
- **WHEN** a page asks for a control to be set and a controller then moves the same control
- **THEN** the page shows the controller's value

#### Scenario: Two windows
- **WHEN** a message sent from one window changes the script's state
- **THEN** both windows show the new state

### Requirement: Devices are the host's
The host SHALL open the audio output and input, every MIDI input and the MIDI outputs a studio names. MIDI notes SHALL play the studio's live track without passing through the script, and the script SHALL be told of every MIDI message. Pages and the script SHALL be able to read the devices' names, sample rate, block size and input level, and SHALL be told when they change. With no audio device the studio SHALL still open and say so.

#### Scenario: A key on a MIDI keyboard
- **WHEN** a key is pressed on a MIDI input while the script is busy
- **THEN** the live track sounds the note in the next block, and the script is told the input's name and the message

#### Scenario: Reading the devices
- **WHEN** a page reads the devices of a host on a sound card at 48 kHz with one MIDI keyboard
- **THEN** the answer names the sound card, its 48,000 Hz and its block size, and the keyboard

#### Scenario: No sound card
- **WHEN** the host could open no audio device
- **THEN** the studio opens, the answer gives the reason and no device, and the windows load

### Requirement: A studio reaches only its own API
A studio's script and pages SHALL be able to use only the studio's calls and events. They SHALL NOT read or write files outside the studio's folder, and SHALL NOT reach the network. The host SHALL serve a studio only to itself on this computer.

#### Scenario: A file outside the studio
- **WHEN** a script asks for a file above the studio's folder
- **THEN** the call is refused with a message naming the path

#### Scenario: Another computer
- **WHEN** another computer asks the host for a studio's page
- **THEN** it gets nothing

### Requirement: Git is the save
A studio SHALL be a git repository. Saving SHALL record every change in the folder as one commit with a message. The host SHALL list a studio's versions, and SHALL bring back an earlier version of the whole studio or of one file as a new change that leaves every recorded version in place. The host SHALL NOT push, pull or change a remote. Without git, saving SHALL say so and the studio SHALL still play.

#### Scenario: Saving
- **WHEN** a patch and the script have changed and the studio is saved with a message
- **THEN** one new version holds both changes and that message, and nothing is left unsaved

#### Scenario: An earlier patch
- **WHEN** one patch is brought back from an earlier version while the studio plays
- **THEN** that track has the earlier sound, every other file is as it was, and all versions are still listed

#### Scenario: Undoing a restore
- **WHEN** the whole studio is brought back from an earlier version and then the version before that restore is brought back
- **THEN** the studio is as it was before the first restore

#### Scenario: No git
- **WHEN** the studio is saved on a computer without git
- **THEN** a message says that git is needed to save, and the studio plays on

### Requirement: A snapshot before and after every change
Before the host applies a change to a studio (a saved file it reloads, a patch chosen for a track, a version brought back) it SHALL record a snapshot of the folder as it is, and once the change is applied it SHALL record another. Any snapshot SHALL be brought back like a version. Every snapshot SHALL be kept for good. The host SHALL list saved versions apart from the full timeline of snapshots and saves.

#### Scenario: Stepping back from a change
- **WHEN** a patch file is saved twice with different sounds and the snapshot from before the second is brought back
- **THEN** the track has the first sound and the file holds it

#### Scenario: A change that fails
- **WHEN** a saved script has a mistake and is not applied
- **THEN** the snapshot from before it can be brought back, and the folder then holds the working script

#### Scenario: Going back in time
- **WHEN** five changes are applied, the studio is saved, and the snapshot after the second change is brought back
- **THEN** the studio is as it was after the second change, and the timeline still holds all five and the save

#### Scenario: Versions and the timeline
- **WHEN** five changes are applied and the studio is then saved
- **THEN** the saved versions gain exactly one, and the timeline gains the snapshots and that save

### Requirement: A studio keeps its data in files
The script SHALL read and write named data as plain files in the studio's folder through the host. A write SHALL replace the whole file or leave it as it was. Data files SHALL be part of every snapshot and version. A data file saved from outside SHALL be given to the script. A name that would leave the data folder SHALL be refused.

#### Scenario: Opened where it was left
- **WHEN** a script writes its steps as data, the host is closed and the studio is opened again
- **THEN** the script reads the same steps and plays them

#### Scenario: Edited from outside
- **WHEN** a data file is saved by another program while the studio plays
- **THEN** the script is given the new data and what it schedules next follows it

#### Scenario: A name outside the folder
- **WHEN** a script writes data under a name that points above the data folder
- **THEN** the write is refused with a message naming it, and no file is written

### Requirement: The script sends MIDI
The script SHALL send a MIDI message to a MIDI output by name, at once or at a beat, where it SHALL leave on the frame of that beat. Pages and the script SHALL be able to read the outputs' names. A message for an output that is not there SHALL be reported once and SHALL NOT stop the studio.

#### Scenario: A light follows the step
- **WHEN** a script schedules a note message to an output on every beat
- **THEN** the output receives each on the frame of its beat

#### Scenario: An output that is not there
- **WHEN** a script sends many messages to an output that is not connected
- **THEN** one message names the output, and the studio plays on

### Requirement: A studio is rendered without a sound card
The host SHALL play a studio for a given number of bars with no audio device and no window, with the script answering as it does live, and SHALL write the sound of each track and of the mix, figures for level and brightness over time, and the frame of every event. Two renders of the same studio SHALL give the same events and the same sound.

#### Scenario: Checking a sequencer without ears
- **WHEN** a studio whose script plays a note on every beat is rendered for two bars at 120 beats per minute
- **THEN** the events list eight notes 24,000 frames apart at 48 kHz, and the track's sound rises at each

#### Scenario: Rendered twice
- **WHEN** the same studio is rendered twice
- **THEN** both renders list the same events and hold the same samples

#### Scenario: A studio that cannot play
- **WHEN** a studio whose script has a mistake is rendered
- **THEN** the render fails, names the file and the mistake, and writes no sound

### Requirement: The host keeps a log in the studio
The host SHALL write to a log file in the studio each change it applied, each call it refused with the reason, each late event and each error in a hook, with the time and the file or hook concerned. The log SHALL NOT be part of snapshots or versions. Every refusal, in the log and in a call's answer, SHALL say what was given and what would have been accepted.

#### Scenario: An agent finds its mistake
- **WHEN** a script schedules a change to a control its track does not have
- **THEN** the log names the control, the track and the controls that track does have

#### Scenario: A reload is recorded
- **WHEN** a saved patch is applied
- **THEN** the log names the file and that it was applied

### Requirement: The host says what is missing
The host SHALL check that what a studio needs is present (git, Node at a version it accepts, its own files and an audio device) and SHALL report for each whether it was found and the command that provides it. A missing part SHALL NOT be installed without being asked for.

#### Scenario: Node is missing
- **WHEN** the check runs on a computer without Node
- **THEN** it lists Node as missing with the command that installs it, lists what was found, and changes nothing

### Requirement: Realtime bindings are built from parts
`studio.yaml` SHALL bind a source (a MIDI control, a note or a key range) through optional shaping to a target (a track's control, level or mute, a note on a track, the transport, or a named value), taking effect at once, on the next beat or on the next bar. The host SHALL run a binding on the audio path without the script or a page, and SHALL then tell them the value. Any source SHALL work with any target it can drive.

#### Scenario: A filter sweep from a knob
- **WHEN** a knob bound to a track's control is turned while the script is busy and every window is closed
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
- **THEN** the page shows the new value, and the sound did not wait for the page

### Requirement: A binding that cannot work is refused
A binding that names a part the host does not have, a target its track does not have, or a source and target that cannot be joined SHALL be refused when the studio opens, with a message that names the binding, what is wrong and what would be accepted.

#### Scenario: A binding to a missing control
- **WHEN** `studio.yaml` binds a knob to a control its track's patch does not have
- **THEN** the studio does not open, and the message names the control, the track and the controls it has

#### Scenario: An unknown part
- **WHEN** a binding names a shaping the host does not have
- **THEN** the studio does not open, and the message lists the shapings there are
