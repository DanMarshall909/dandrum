# groovebox Specification

## Purpose
Defines the Dandrum Groovebox: a loop-based step sequencer that sends and records MIDI, hosts CLAP and VST3 plugins, and saves its projects as YAML.

## Requirements
### Requirement: Loop patterns of steps

The groovebox SHALL loop a pattern of 8 tracks. Each track SHALL have its own length of 1 to 64 steps, where a step is a sixteenth note and holds up to 8 notes. There SHALL be 16 patterns, and one chosen while playing SHALL start when the current one ends.

#### Scenario: A pattern repeats in time
- **WHEN** a pattern with a note on its first step plays at 120 beats per minute
- **THEN** that note starts at frame 0 and again every 96,000 frames at 48 kHz, whatever the block size

#### Scenario: Tracks of different lengths
- **WHEN** one track has 16 steps and another has 12
- **THEN** each repeats after its own number of steps

#### Scenario: Changing pattern while playing
- **WHEN** another pattern is chosen in the middle of a loop
- **THEN** the current pattern plays to its end and the chosen one follows without a gap

#### Scenario: Swing
- **WHEN** swing is 75%
- **THEN** every second step starts half a step late

### Requirement: Play an arrangement

A project SHALL hold an arrangement of up to 64 sections, each a pattern and 1 to 64 plays. With the arrangement on, Play SHALL start at the first section, each section SHALL follow without a gap, and playing SHALL stop after the last. A pattern chosen while it plays SHALL turn the arrangement off. The panel SHALL add the selected pattern as a section, clear the arrangement, and show the playing section. The project file SHALL keep both.

#### Scenario: Sections play in order and stop
- **WHEN** the arrangement is pattern 1 twice then pattern 4 once, it is on, and Play is pressed
- **THEN** pattern 1 plays twice, pattern 4 follows without a gap and plays once, its notes end, and playing stops

#### Scenario: The musician takes over
- **WHEN** a pattern is chosen while the arrangement plays
- **THEN** the arrangement is off, and that pattern starts when the current one ends and loops

#### Scenario: Turned on while playing
- **WHEN** the arrangement is turned on while a pattern loops
- **THEN** the pattern plays to its end and the first section follows

#### Scenario: Nothing arranged
- **WHEN** the arrangement is on and has no sections, and Play is pressed
- **THEN** the selected pattern loops as it does with the arrangement off

#### Scenario: Building it on the panel
- **WHEN** pattern 2 is selected and + Song is pressed twice, then pattern 5 is selected and + Song is pressed once
- **THEN** the arrangement is pattern 2 twice then pattern 5 once, and the panel shows it

#### Scenario: Saved with the project
- **WHEN** a project with an arrangement that is on is saved and opened
- **THEN** it has the same sections and the arrangement is on

#### Scenario: A mistake in the arrangement
- **WHEN** a file gives a section a pattern of 17 or 0 plays
- **THEN** it is refused with a message naming the section and the value

### Requirement: Send MIDI

The groovebox SHALL send each track's notes and knob values as MIDI on that track's channel. Every note it starts SHALL end, including when playback stops, a track is muted or a note repeats.

#### Scenario: No note is left sounding
- **WHEN** playback stops while a note sounds
- **THEN** the end of that note is sent at once

#### Scenario: A repeated note
- **WHEN** a note starts again before its previous length has passed
- **THEN** the end of the first is sent before the start of the second

#### Scenario: Keys follow the selected track
- **WHEN** a key is held while another track is selected, then released
- **THEN** the note ends on the track where it started

### Requirement: Record keys

With record on, the groovebox SHALL record the notes played on the selected track. While the loop plays it SHALL add them to the pattern; while stopped it SHALL write each note or chord to the current step and move on when the keys are released. Undo SHALL restore the pattern as it was before recording.

#### Scenario: Live recording
- **WHEN** a key is played slightly early or late during the loop with quantise on
- **THEN** it is recorded on the nearest step with its velocity and length, and does not sound twice as it is recorded

#### Scenario: Recording without quantise
- **WHEN** a key is played late during the loop with quantise off
- **THEN** it plays back as late as it was played

#### Scenario: Step recording
- **WHEN** a chord is played and released while stopped with record on
- **THEN** the chord is on the current step and the next step becomes current

#### Scenario: Undo a recording
- **WHEN** undo is pressed after recording
- **THEN** the pattern is as it was before, and pressing undo again brings the recording back

### Requirement: Record knobs

Each track SHALL have 8 knobs, each with a MIDI controller number that can be learned. A turn, from the panel or that controller, SHALL be sent at once. With record on it SHALL also be stored on the steps that pass, and steps without a stored value SHALL return to the knob's own value.

#### Scenario: Recording a knob
- **WHEN** a controller moves during the loop with record on
- **THEN** its values are stored on the steps that pass and are sent again on the next loop

#### Scenario: A value for one step
- **WHEN** a step is chosen for editing and a knob is turned
- **THEN** only that step has the value, and the next step sends the knob's own value

#### Scenario: Learning a controller
- **WHEN** a knob is learning and a MIDI controller moves
- **THEN** that controller works that knob from then on

### Requirement: Plugin chains

Each track SHALL play its notes through a chain of CLAP and VST3 plugins: at most one instrument, then effects in order. Slots SHALL be able to be added, removed, reordered, bypassed and opened. A plugin that cannot be loaded SHALL be reported and SHALL keep its place and saved state.

#### Scenario: A CLAP instrument and effect
- **WHEN** a pattern plays through Dandrum's CLAP instrument followed by its CLAP gain effect
- **THEN** the instrument is heard as the effect changes it

#### Scenario: A VST3 instrument
- **WHEN** a pattern plays through the Dandrum Patch Player VST3
- **THEN** the instrument is heard

#### Scenario: A knob on a plugin parameter
- **WHEN** a knob is assigned to a plugin parameter and a step stores a value for it
- **THEN** the parameter has that value on that step

#### Scenario: A missing plugin
- **WHEN** a project names a plugin that is not installed
- **THEN** the project opens, names the plugin, and saves its entry unchanged

### Requirement: Projects are YAML files

A project SHALL be saved as a YAML file that lists only the tracks, patterns and steps that are used. Plugin state SHALL be saved in files beside it. A file that is not valid SHALL be refused with a message that says what is wrong, and SHALL leave the open project as it was.

#### Scenario: Save and open
- **WHEN** a project with notes, stored knob values and plugins is saved and opened
- **THEN** it has the same patterns, settings, chains and plugin state, and the same track, pattern and metronome setting are selected

#### Scenario: Written by hand
- **WHEN** a file gives only a version and one step with one note number
- **THEN** it opens, and everything else has its default

#### Scenario: A mistake in the file
- **WHEN** a file has a value out of range or an unknown name
- **THEN** it is refused with a message naming the value

### Requirement: A groovebox panel

The panel SHALL show 16 step buttons with pages, 8 tracks with mutes, 16 patterns, 8 knobs, transport, the selected track's chain and a playable keyboard. A click on a step button SHALL turn the step on or off, and lights SHALL show the playing step, stored notes and stored knob values.

#### Scenario: Programming a beat
- **WHEN** steps are clicked and play is pressed
- **THEN** those steps are lit, a light follows the playing step, and their notes play

#### Scenario: Pages
- **WHEN** a track is longer than 16 steps and the second page is chosen
- **THEN** the step buttons show and edit steps 17 to 32
