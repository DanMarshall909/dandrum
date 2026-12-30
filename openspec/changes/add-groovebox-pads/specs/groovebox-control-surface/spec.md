## Purpose
Defines how the groovebox is played by hand: its Drums, Synth and Steps modes, pads, held buttons, Capture, Keep and Go Back, and the Pioneer DDJ-SX2 as its control surface.

## ADDED Requirements

### Requirement: Drums and Synth modes

For playing, the groovebox SHALL be in Drums or Synth mode, and one button SHALL change it. The mode SHALL be the kind of the selected track: changing mode selects the last used track of that kind, and selecting a track sets its mode. If a project has no drum track, Drums mode SHALL make the first empty track one. Only the pads and the selected track SHALL change with the mode.

#### Scenario: Changing mode
- **WHEN** the mode button is pressed in Synth mode while the loop plays
- **THEN** the last used drum track is selected, the pads play drums, and the loop goes on without a change in sound

#### Scenario: Selecting a track
- **WHEN** a synth track is selected in Drums mode
- **THEN** the groovebox is in Synth mode

#### Scenario: Keys and pads held during a change
- **WHEN** the mode changes while a pad is held and the pad is then released
- **THEN** its note ends on the track where it started

#### Scenario: No drum track
- **WHEN** Drums mode is chosen in a project with only synth tracks and one of them has no notes and no plugins
- **THEN** that track becomes a drum track and is selected

#### Scenario: No room for a drum track
- **WHEN** Drums mode is chosen and no track is a drum track or empty
- **THEN** nothing changes and the panel says why

### Requirement: Pads play drums

In Drums mode the 16 pads SHALL play 16 fixed notes, MIDI notes 36 to 51, on the selected drum track. The pad for a sound SHALL never change.

#### Scenario: The same pad is the same sound
- **WHEN** a pad is hit, another drum track is selected, and the pad is hit again
- **THEN** both tracks receive the same note number

### Requirement: Pads play a scale

In Synth mode the pads SHALL play notes of the project's scale and root on the selected synth track. The lower row SHALL rise by one scale note per pad from left to right across both hands, and each upper pad SHALL be one octave above the pad below it. The octave SHALL be adjustable.

#### Scenario: A minor scale
- **WHEN** the scale is natural minor on C and the lower row is played from left to right
- **THEN** the notes are C, D, E flat, F, G, A flat, B flat and C

#### Scenario: The pad above
- **WHEN** a lower pad and the pad above it are hit
- **THEN** the second note is 12 semitones above the first

#### Scenario: Moving up an octave
- **WHEN** the octave is raised while a pad is held
- **THEN** the held note ends when its pad is released, and the next hit is 12 semitones higher

### Requirement: Notes have colours

Each of the 12 notes SHALL have its own colour, the same in every octave, scale and project. The colours SHALL go round the colour wheel in fifths, so that notes a fifth apart have neighbouring colours and notes a semitone apart have contrasting ones. In Synth mode each pad SHALL have the colour of the note it plays. The panel SHALL use the same colours for its pads, keyboard and the steps of a synth track, and SHALL also show the name of each pad's note.

#### Scenario: Octaves match
- **WHEN** Synth mode is on
- **THEN** each upper pad has the same colour as the pad below it

#### Scenario: Notes that fit and notes that clash
- **WHEN** the colours of C, G and C sharp are compared
- **THEN** G is one twelfth of the colour wheel from C, and C sharp is five twelfths from C

#### Scenario: Another scale
- **WHEN** the root or the scale changes
- **THEN** each pad takes the colour of its new note, and C has the colour that it had before

#### Scenario: Watching a melody
- **WHEN** the pattern or the keyboard plays a note of a pad in Synth mode
- **THEN** that pad goes dark while the note plays and then has its colour again

### Requirement: Steps mode

In Steps mode the 16 pads SHALL be 16 steps of one drum sound on the selected drum track. A hit SHALL set an empty step, with the velocity of the hit, or clear a set one, without playing the sound at once. Other sounds on the step SHALL NOT change. Steps mode SHALL be entered and left while the loop plays, and leaving it SHALL return to the mode before it.

#### Scenario: Programming a kick
- **WHEN** the kick is chosen and the pads for steps 1, 5, 9 and 13 are hit
- **THEN** the pattern plays the kick on those steps, each as hard as its pad was hit

#### Scenario: Clearing a step
- **WHEN** a step has a kick and a snare, the snare is chosen and the pad of that step is hit
- **THEN** the step has only the kick, and undo brings the snare back

#### Scenario: Entering from Synth mode
- **WHEN** Steps mode is entered from Synth mode and left again
- **THEN** the pads first show the last used drum track, and then play the synth track as before

#### Scenario: Steps after the end
- **WHEN** the drum track has 12 steps and the pad for step 13 is hit
- **THEN** nothing changes

### Requirement: Moving through a long loop

In Steps mode the pads SHALL show one part of 16 steps of the drum track. A strip SHALL stand for the whole loop: touching or sliding along it SHALL show the part at that place. The part SHALL NOT change by itself while the loop plays. Moving through the loop SHALL NOT change where it plays.

#### Scenario: Going to a part
- **WHEN** the drum track has 64 steps and the strip is touched just past its middle
- **THEN** the pads show and change steps 33 to 48

#### Scenario: Sliding
- **WHEN** a finger slides along the whole strip on a track of 64 steps
- **THEN** the pads show each of the four parts in turn

#### Scenario: One part
- **WHEN** the drum track has 16 steps and the strip is touched anywhere
- **THEN** the pads still show steps 1 to 16

### Requirement: A cursor over the steps

In Steps mode a jog wheel SHALL move a cursor step by step through the drum track, and all drum sounds on a step SHALL sound as the cursor reaches it, without being recorded. Past the last step shown, the pads SHALL show the next part, and past the end of the loop the first; backwards likewise. While the wheel is touched, a knob SHALL change only the step under the cursor.

#### Scenario: Hearing the steps
- **WHEN** the cursor moves over a step with a kick and a snare and then an empty step
- **THEN** both sounds play once at their stored velocities, and the empty step is silent

#### Scenario: Into the next part
- **WHEN** the drum track has 32 steps, the cursor is on step 16 and moves one step forward
- **THEN** the pads show steps 17 to 32 and the cursor is on step 17

#### Scenario: Around the end
- **WHEN** the cursor is on the last step of the loop and moves one step forward
- **THEN** it is on step 1 and the pads show steps 1 to 16

#### Scenario: A fast turn
- **WHEN** the wheel moves the cursor over several steps at once
- **THEN** each step that it passed sounds in order, and no note is left sounding

#### Scenario: A knob on one step
- **WHEN** the wheel is touched with the cursor on step 5 and a knob is turned
- **THEN** only step 5 has the value, and once the wheel is let go the knob works the whole track again

### Requirement: Steps mode lights

In Steps mode a pad SHALL be lit, in one colour for all steps, when its step has the chosen drum sound. The step that is playing SHALL be shown by reversing its light. While the jog wheel is touched, the pad under the cursor SHALL blink.

#### Scenario: Seeing a pattern
- **WHEN** the chosen sound is on steps 1 and 5 and the loop is stopped
- **THEN** only the pads for steps 1 and 5 are lit

#### Scenario: The running light
- **WHEN** the loop plays past a set step and an empty one
- **THEN** the pad of the set step goes dark and the pad of the empty step lights up while each plays

### Requirement: Choosing a drum sound

The drum sound for Steps mode SHALL be chosen with a selector that moves through the 16 sounds in the order of the pads and stops at the first and last. Hitting a pad in Drums mode SHALL choose its sound too. While the loop is stopped, choosing with the selector SHALL play the sound; while it plays, it SHALL NOT. The panel SHALL show which sound is chosen.

#### Scenario: Turning the selector
- **WHEN** the selector is turned one step up while the loop plays in Steps mode
- **THEN** the pads show the steps of the next sound, and no extra sound is heard

#### Scenario: From playing to steps
- **WHEN** the snare pad is hit in Drums mode and Steps mode is entered
- **THEN** the pads show the steps of the snare

### Requirement: Keyboard and pads have their own tracks

While a pad controller is connected, other MIDI keyboards SHALL play the last used synth track in both modes. Without one they SHALL play the selected track. With record on, what each plays SHALL be recorded on its own track.

#### Scenario: Both hands at once
- **WHEN** Drums mode is on, record is on, and the loop plays while a pad and a key with the same note number are played together
- **THEN** the drum track and the synth track each sound and record their own note, and each ends when its own pad or key is released

#### Scenario: A keyboard alone
- **WHEN** no pad controller is connected and a drum track is selected
- **THEN** the keyboard plays the drum track

### Requirement: Pads respond to strength

A pad SHALL play as hard as it is hit, scaled by an adjustable sensitivity that is saved with the app and not with the project. The lightest hit SHALL be audible.

#### Scenario: Soft and hard
- **WHEN** a pad reports a strength of 1 and later 127 at the default sensitivity
- **THEN** the first note has a velocity of at least 20, the second has 127, and strengths between them never give a lower velocity for a harder hit

### Requirement: Note Repeat

While Repeat is held, a held pad or key SHALL repeat at the chosen rate, in time with the loop and its swing, at the strength of its hit. The rates SHALL be a quarter, an eighth, a sixteenth and a thirty-second note. Recording SHALL store each repeat.

#### Scenario: Rolling a hi-hat
- **WHEN** Repeat is held at a sixteenth note and a pad is held for one beat of the playing loop
- **THEN** the note plays on each of the four steps with the velocity of the hit

#### Scenario: Changing the rate
- **WHEN** the rate is doubled while a pad repeats
- **THEN** the pad repeats twice as fast from the next repeat

#### Scenario: Letting go
- **WHEN** either Repeat or the pad is released
- **THEN** the repeats stop and no note is left sounding

#### Scenario: While stopped
- **WHEN** Repeat and a pad are held while the loop is stopped
- **THEN** the note repeats at the project's tempo and nothing is recorded

### Requirement: Erase

While Erase is held, holding a pad or key SHALL remove its note from the steps that pass, without playing it. While the loop is stopped, it SHALL remove the note from the whole pattern. Undo SHALL restore the pattern.

#### Scenario: Erasing part of a loop
- **WHEN** Erase and a pad are held while two steps of the loop pass
- **THEN** that pad's notes are gone from those two steps, and other notes and steps are unchanged

#### Scenario: Erasing while stopped
- **WHEN** Erase is held and a pad is hit while the loop is stopped
- **THEN** that pad's notes are gone from the pattern, and undo brings them back

### Requirement: Capture

While the loop plays, the groovebox SHALL remember the notes that are played without being recorded. Capture SHALL add those of the last pass, as long as each track's own length, to the pattern as if they had been recorded, following the quantise setting. Undo SHALL remove them.

#### Scenario: Keeping what was played
- **WHEN** a beat is played for two passes with record off and Capture is pressed
- **THEN** the pattern has the notes of the last pass, on the steps where they were played, and plays them from the next pass

#### Scenario: Drums and synth together
- **WHEN** pads and keys were both played before Capture is pressed
- **THEN** each track has its own notes, and one undo removes both

#### Scenario: Nothing to keep
- **WHEN** nothing was played and Capture is pressed
- **THEN** the pattern and undo are unchanged

### Requirement: Keep and Go Back

Keep SHALL mark the project as it is: patterns, tempo, tracks, knob values, chains and plugin settings. Go Back SHALL return to the last mark without stopping the loop, and a second Go Back SHALL return to what was left. Opening or starting a project SHALL mark it. Marks SHALL NOT change the saved file.

#### Scenario: Undoing an experiment
- **WHEN** Keep is pressed, then notes, tempo, a knob and a plugin's own setting are changed, then Go Back is pressed while the loop plays
- **THEN** all of them are as they were at Keep, and the loop plays on from the same place

#### Scenario: Changing your mind
- **WHEN** Go Back is pressed twice
- **THEN** the project is as it was before the first press

#### Scenario: A plugin that was removed
- **WHEN** a plugin is removed after Keep and Go Back is pressed
- **THEN** the plugin is back in its place with its settings

### Requirement: The DDJ-SX2 works without set-up

A connected Pioneer DDJ-SX2 SHALL be recognised by its name, also when it is plugged in while the app runs. Its controls SHALL have fixed places that a project cannot change. A control with no use SHALL do nothing: it SHALL NOT play a note or turn a knob.

#### Scenario: Plugging it in
- **WHEN** a DDJ-SX2 is connected while the app runs, and a pad is hit
- **THEN** the pad plays without any setting being changed

#### Scenario: A button without a use
- **WHEN** a button that has no use is pressed, or a tempo slider or the left jog wheel is moved
- **THEN** no note is played, no knob changes and nothing is recorded

#### Scenario: Unplugging it
- **WHEN** it is unplugged while a pad and Repeat are held
- **THEN** the note ends, Repeat is off and the app plays on

### Requirement: DDJ-SX2 pads sound at once

A pad of the DDJ-SX2 SHALL start its note when the first message of a hit arrives, and one hit SHALL play one note. In a pad mode of the DDJ-SX2 that reports no strength, a pad SHALL play at a fixed velocity.

#### Scenario: The note message comes late
- **WHEN** a pad reports its strength and its note message follows 31 ms later
- **THEN** one note starts at the time of the first message, and it ends when the pad is released

#### Scenario: Fast rolls
- **WHEN** two pads are hit 4 ms apart
- **THEN** both notes play, each with its own velocity

#### Scenario: Another pad mode
- **WHEN** a pad is hit while the controller is in Hot Cue mode
- **THEN** the same sound plays at a velocity of 100

### Requirement: DDJ-SX2 knobs do not jump

The eight knobs along the top of the DDJ-SX2 SHALL work the eight knobs of the selected track, in the same order. After a track or mode change, a knob with end stops SHALL have no effect until it passes the current value.

#### Scenario: Picking up a value
- **WHEN** a track is selected whose first knob is at 100 while the controller's first knob is at 20, and it is then turned up
- **THEN** the value stays at 100 until the controller's knob reaches it, and follows from there

### Requirement: DDJ-SX2 faders are track volumes

The channel faders 1 to 4 of the DDJ-SX2, by the numbers printed on it, SHALL set the volume of tracks 1 to 4. After a project opens or a volume changes in another way, a fader SHALL have no effect until it passes the current volume. The level lights beside them SHALL show how loud each track is.

#### Scenario: Turning a track down
- **WHEN** fader 2 is moved from the top to the bottom while tracks 1 and 2 play
- **THEN** track 2 fades out, track 1 does not change, and the panel shows the new volume

#### Scenario: Opening a project
- **WHEN** a project opens with track 1 at half volume while fader 1 is at the top
- **THEN** the volume stays at half until the fader reaches it

### Requirement: Load an instrument by hand

LOAD on a track SHALL select the track and show a list of instruments: the instrument plugins that were found, and the Dandrum patches in the patch folders. The selector SHALL move through the list, and pressing it SHALL put the chosen instrument on the track. The list SHALL stay open, so that others can be tried, until LOAD is pressed again. The same SHALL work with the mouse on the panel.

#### Scenario: Trying instruments
- **WHEN** LOAD is pressed for track 2, the selector is turned to an instrument and pressed, and a pad is hit
- **THEN** the pad plays that instrument on track 2, and the list is still open

#### Scenario: Loading while the loop plays
- **WHEN** an instrument is loaded while the loop plays
- **THEN** the other tracks play on without a gap, and the old instrument plays until the new one is ready

#### Scenario: What stays
- **WHEN** a track with notes, a volume and effects gets another instrument
- **THEN** its notes, volume and effects are as they were, and Go Back brings the old instrument back with its settings

#### Scenario: A Dandrum patch
- **WHEN** a patch file is chosen in the list
- **THEN** the track plays that patch, and its knobs work the patch's own knobs

#### Scenario: An instrument that does not load
- **WHEN** the chosen instrument cannot be loaded
- **THEN** the old one stays and the panel says why

#### Scenario: The selector afterwards
- **WHEN** the list is closed with LOAD in Steps mode
- **THEN** the selector chooses the drum sound again

### Requirement: DDJ-SX2 lights show what is happening

The pads and buttons of the DDJ-SX2 SHALL be lit to show the state of the groovebox: the mode, play, record, Repeat, Erase and the track whose list is open. In Drums mode the pads SHALL be dark, and each SHALL light up while its sound plays.

#### Scenario: A pad's sound plays
- **WHEN** a pattern in Drums mode plays a note that belongs to a pad
- **THEN** that pad lights up as it plays

#### Scenario: Closing the app
- **WHEN** the app closes
- **THEN** the lights that it turned on are off

### Requirement: The panel shows the same controls

The panel SHALL show the mode, the chosen drum sound, the 16 pads, Repeat with its rate, Erase, Capture, Keep and Go Back, each in a fixed place, so that they also work without a controller. A click with the right mouse button SHALL keep Repeat or Erase held until it is clicked again.

#### Scenario: Without a controller
- **WHEN** Repeat is locked on with the right mouse button and a pad on the panel is held with the left
- **THEN** the pad repeats
