## MODIFIED Requirements

### Requirement: Send MIDI

The groovebox SHALL send each track's notes and knob values as MIDI on that track's channel. Every note it starts SHALL end, including when playback stops, a track is muted or a note repeats.

#### Scenario: No note is left sounding
- **WHEN** playback stops while a note sounds
- **THEN** the end of that note is sent at once

#### Scenario: A repeated note
- **WHEN** a note starts again before its previous length has passed
- **THEN** the end of the first is sent before the start of the second

#### Scenario: Keys follow the selected track
- **WHEN** no pad controller is connected and a key is held while another track is selected, then released
- **THEN** the note ends on the track where it started

### Requirement: Projects are YAML files

A project SHALL be saved as a YAML file that lists only the tracks, patterns and steps that are used. It SHALL say which tracks are drum tracks; a track that does not say SHALL be a synth track. Plugin state SHALL be saved in files beside it. A file that is not valid SHALL be refused with a message that says what is wrong, and SHALL leave the open project as it was.

#### Scenario: Save and open
- **WHEN** a project with notes, stored knob values and plugins is saved and opened
- **THEN** it has the same patterns, settings, chains and plugin state, and the same track, pattern and metronome setting are selected

#### Scenario: Kinds of track
- **WHEN** a project with a drum track and a scale is saved and opened
- **THEN** the track is a drum track and the scale, its root and the octave are the same

#### Scenario: A file from before track kinds
- **WHEN** a file without track kinds is opened
- **THEN** every track is a synth track and plays as before

#### Scenario: Written by hand
- **WHEN** a file gives only a version and one step with one note number
- **THEN** it opens, and everything else has its default

#### Scenario: A mistake in the file
- **WHEN** a file has a value out of range or an unknown name
- **THEN** it is refused with a message naming the value

### Requirement: A groovebox panel

The panel SHALL show 16 step buttons with pages, 8 tracks with mutes, 16 patterns, 8 knobs, transport, the selected track's chain and a playable keyboard. A click on a step button SHALL turn the step on or off, or on a drum track only the sound of the last pad hit, and lights SHALL show the playing step, stored notes and stored knob values.

#### Scenario: Programming a beat
- **WHEN** steps are clicked and play is pressed
- **THEN** those steps are lit, a light follows the playing step, and their notes play

#### Scenario: Pages
- **WHEN** a track is longer than 16 steps and the second page is chosen
- **THEN** the step buttons show and edit steps 17 to 32

#### Scenario: Steps of one drum sound
- **WHEN** a drum track has a kick on step 1, the snare pad was hit last, and step 1 is clicked
- **THEN** step 1 has the kick and the snare, and the lit steps are those of the snare
