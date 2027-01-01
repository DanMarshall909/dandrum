## Purpose

How a studio's logic is written: one script of named hooks that the host calls, the state it shows to pages, and
ready-made patterns to build a sequencer from.

## ADDED Requirements

### Requirement: A script is a set of hooks
A studio's script SHALL give the host named hooks: the events of a span of beats, a MIDI message received, a named message from a page, changed data, and the transport starting and stopping. A hook that is left out SHALL do nothing. A hook that fails SHALL show its error in every window and SHALL NOT stop the studio or the other hooks.

#### Scenario: A script with one hook
- **WHEN** a script gives only the hook for a span of beats
- **THEN** the studio opens and plays what that hook returns, and MIDI and page messages are ignored by the script

#### Scenario: A hook fails
- **WHEN** the hook for a page's message throws an error
- **THEN** every window shows the hook's name and the error, and the transport and the other hooks go on

### Requirement: The host keeps events ahead of the playhead
While the transport plays, the host SHALL ask the script for each span of beats exactly once, in order, far enough ahead that a set number of beats past the playhead is always scheduled. A script SHALL set no timers to play in time. A script that is slow to answer SHALL leave what is already scheduled playing on its frames.

#### Scenario: A looping bar
- **WHEN** the span hook returns one note on each whole beat of any span
- **THEN** a note starts on every beat for as long as the studio plays, each on its frame, none twice

#### Scenario: A slow script
- **WHEN** the script does nothing for half a bar while a bar is scheduled ahead
- **THEN** every event in that half bar happens on its frame and the late count is 0

#### Scenario: A very slow script
- **WHEN** the script answers a span after its beats have passed
- **THEN** its events happen at once, the late count says how many, and the next spans are asked for as usual

### Requirement: State goes to pages and messages come back
The script SHALL publish its state as plain data, and every open page SHALL receive the latest state when it opens and whenever it changes. A page SHALL send the script a named message with a value and SHALL receive the hook's answer. A message with a name the script has no hook for SHALL be refused with a message naming it.

#### Scenario: A page toggles a step
- **WHEN** a page sends the message to turn a step on and the script publishes its new state
- **THEN** the page shows the step on, and the step plays from the next span asked for

#### Scenario: A page opened later
- **WHEN** a window is opened after the state has changed many times
- **THEN** its page has the latest state before it first draws

### Requirement: Worked examples an agent builds from
A guide for agents SHALL hold worked examples of hooks with the rules that keep them correct: a row of steps, a loop of a given length, swing, a song order and lights on a controller. Each example SHALL be a file that a test runs against the studio API, and each SHALL give the same events however the time is divided into spans.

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

### Requirement: An agent builds a step sequencer from a new studio
Given only the guide and a new studio, an agent SHALL be able to add a drum track and a bass track, a page of sixteen steps with play, stop and tempo, a control sweep over a bar, and lights on a controller that follow the playing step, without compiling anything and without changing Dandrum.

#### Scenario: Built by prompting
- **WHEN** an agent that has only the guide is asked for that sequencer in a new studio
- **THEN** the studio opens, its steps play on their frames on both tracks, the sweep is measured in the output, the lights follow the step, and Dandrum's repository is unchanged
