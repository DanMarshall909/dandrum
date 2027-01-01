## Purpose

How a studio's logic is written: one script of named hooks that the host calls, the state it shows to pages, and
worked examples to build a sequencer from.

## ADDED Requirements

### Requirement: A script is a set of hooks
A studio's script SHALL give the host named hooks: the events of a span of beats, a MIDI message received, a named request from a page, a bound value changed, changed data, a song opened, and the transport starting and stopping. A hook that is left out SHALL do nothing. A hook that fails SHALL show its error in every window and the log and SHALL NOT stop the studio or the other hooks.

#### Scenario: A script with one hook
- **WHEN** a script gives only the hook for a span of beats
- **THEN** the studio opens and the events that hook returns happen, and MIDI messages reach no hook

#### Scenario: A hook fails
- **WHEN** the hook for a page's request throws an error
- **THEN** every window and the log show the hook's name and the error, and the span hook's events go on

### Requirement: The host keeps events ahead of the playhead
While the transport plays, the host SHALL ask the script for spans of beats in order so that a set time past the playhead is always scheduled, and SHALL ask for the first span before Play's first frame. Each beat SHALL be covered by exactly one answer in force. A script SHALL set no timers to play in time. A script that is slow to answer SHALL leave what is scheduled happening on its frames.

#### Scenario: A looping bar
- **WHEN** the span hook returns one note on each whole beat of any span
- **THEN** a note starts on every beat for as long as the studio plays, each on its frame, none twice

#### Scenario: The first beat
- **WHEN** Play is pressed on a script that plays a note on beat 0
- **THEN** the note starts on frame 0 and the late count is 0

#### Scenario: A slow script
- **WHEN** the script does nothing for 100 ms while a quarter of a second is scheduled ahead
- **THEN** every event in that time happens on its frame and the late count is 0

#### Scenario: A very slow script
- **WHEN** the script answers a span after its beats have passed
- **THEN** its events happen at once, the late count says how many, and the next spans are asked for as usual

### Requirement: The script takes back what it answered
The script SHALL be able to take back its answers from a beat onwards, for one track or all; the host SHALL drop the waiting events from that beat and ask for those spans again. Replacing the script SHALL do the same from just past the playhead. Notes that have started SHALL end as scheduled.

#### Scenario: A step is turned on
- **WHEN** a page's request turns on a step and the script takes back from the playhead
- **THEN** the step's note starts the next time its beat comes, if that is further off than the look-ahead, and no other note is lost or doubled

#### Scenario: A script replaced
- **WHEN** a script is replaced while a note it started still sounds
- **THEN** the note ends when it was due to, and no beat has events from both scripts

### Requirement: A script that hangs is restarted
A hook that has not answered within a set time SHALL be stopped and the script started again from its file, with its error in every window and the log. Events already scheduled SHALL happen, and keys, pads and bindings SHALL go on working.

#### Scenario: An endless loop
- **WHEN** a hook never returns
- **THEN** within the set time the script is started again and the log names the hook, and a bound knob and a key on the keyboard worked throughout

### Requirement: State goes to pages and requests come back
The script SHALL publish its state as plain data to the host, and every open page SHALL receive the latest state when it opens and whenever it changes. A page SHALL send the script a named request with a value and SHALL receive the hook's answer. A request with a name the script has no hook for SHALL be refused with a message naming it and the names there are.

#### Scenario: A page toggles a step
- **WHEN** a page sends the request to turn a step on and the script publishes its new state
- **THEN** the page shows the step on

#### Scenario: A page opened later
- **WHEN** a window is opened after the state has changed many times
- **THEN** its page has the latest state before it first draws

#### Scenario: An unknown request
- **WHEN** a page sends a request the script has no hook for
- **THEN** it is refused with the name sent and the names the script answers to

### Requirement: Worked examples an agent builds from
The guide for agents SHALL hold worked examples of hooks with the rules that keep them correct: a row of steps, a loop of a given length, swing, a song order and lights on a controller. Each example SHALL be a file that a test runs against the studio API, and each SHALL give the same events however the time is divided into spans.

#### Scenario: A row of steps
- **WHEN** the example row of sixteen steps with steps 1 and 9 on is looped over one bar of four beats
- **THEN** a note starts on beats 0 and 2 of every bar

#### Scenario: Any division into spans
- **WHEN** an example is asked for one bar as one span, and again as many spans of uneven length
- **THEN** both give the same events

#### Scenario: Swing
- **WHEN** the example swing of 75 percent is applied to a row of sixteenth notes
- **THEN** every second sixteenth starts half a sixteenth late

#### Scenario: An example that no longer fits the API
- **WHEN** a call an example uses is renamed
- **THEN** the example's test fails and names the example

### Requirement: The examples make a step sequencer
Put together in a new studio with nothing compiled, the guide's examples SHALL make a sequencer with a drum track and a bass track, a page of sixteen steps with play, stop and tempo, a control ramp over a bar, and lights on a controller that follow the playing step.

#### Scenario: The sequencer is rendered
- **WHEN** a test builds that studio from the examples in a temporary folder and renders four bars
- **THEN** both tracks' steps start on their frames, the ramp is measured in the bass track's brightness, and Dandrum's repository is unchanged

#### Scenario: The lights follow
- **WHEN** that studio plays to a test MIDI output
- **THEN** the output is sent one light message for each step, stamped with its frame
