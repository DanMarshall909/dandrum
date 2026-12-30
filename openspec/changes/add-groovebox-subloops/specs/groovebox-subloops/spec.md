## Purpose
Defines how a groovebox part is built from subloops that can be reused and nested, and how a player focuses on a passage to refine it, so that a change to a repeated passage is heard everywhere it repeats.

## ADDED Requirements

### Requirement: Parts are made of subloops

A track's part in a pattern SHALL be a subloop. A subloop SHALL be a cell, which holds steps with notes and stored knob values, or a row of slots that each play a subloop of the same track, one after another. Rows SHALL nest up to 8 levels, and a subloop SHALL NOT contain itself. A subloop SHALL be able to be played by several slots and by several patterns.

#### Scenario: A change is heard everywhere
- **WHEN** a part is a row of four slots that all play one cell, and a note of that cell is moved to another step
- **THEN** the note is on the new step in all four repeats

#### Scenario: Nested rows
- **WHEN** a bar is a row of four slots of a one-beat cell, the part is a row of four slots of that bar, and a note is added to the cell
- **THEN** the note plays on all 16 beats of the part

#### Scenario: Subloops of different lengths
- **WHEN** a row has a slot with a one-bar subloop and a slot with a two-bar subloop
- **THEN** the row is three bars long and plays them in that order

#### Scenario: Shared between patterns
- **WHEN** two patterns use the same subloop for a track, and it is changed in one
- **THEN** the other pattern has the change too

### Requirement: Focus on a passage

The groovebox SHALL have a focus: a passage of the pattern that starts and ends on a beat and is at least one beat long. While the loop plays, it SHALL play only the focus, again and again, on all tracks together. With the focus open, the whole pattern SHALL play. A change of focus SHALL NOT stop the loop, change the tempo or leave a note sounding.

#### Scenario: Looping a passage
- **WHEN** the focus is bar 3 of a four-bar pattern and the loop plays
- **THEN** the first step of bar 3 follows the last step of bar 3, on every track

#### Scenario: A shorter part inside the focus
- **WHEN** the focus is bars 3 and 4 and a track's part is one bar long
- **THEN** that part plays twice in each pass of the focus

#### Scenario: Moving the focus while playing
- **WHEN** the focus changes to a passage that does not hold the place that is playing
- **THEN** play goes on to the next beat and continues from the start of the new focus

#### Scenario: Opening the focus
- **WHEN** the focus is opened while bar 3 loops
- **THEN** play goes on into bar 4 and through the whole pattern

### Requirement: Set the focus by hand

The start and the end of the focus SHALL each have a dial that moves it by one beat, or by one bar with a modifier. Neither SHALL pass the other or leave the pattern. One control SHALL widen the focus to the subloop that encloses it, and one SHALL switch between the whole pattern and the last focus. On the DDJ-SX2 the left wheel SHALL set the start and the right wheel the end. The panel SHALL show the focus and SHALL set it with the mouse.

#### Scenario: Narrowing
- **WHEN** the focus is bars 1 to 4 and the start dial is turned forward by two bars
- **THEN** the focus is bars 3 and 4

#### Scenario: The ends cannot cross
- **WHEN** the focus is one beat long and the start dial is turned forward
- **THEN** the focus does not change

#### Scenario: Out by one level
- **WHEN** the focus is the second beat of a bar that is one slot of a row, and the control to widen is used
- **THEN** the focus is that bar

#### Scenario: The whole and back
- **WHEN** the focus is bar 3 and the control for the whole pattern is used twice
- **THEN** the whole pattern plays, and then the focus is bar 3 again

### Requirement: Repeat a passage

Repeat SHALL make the focused passage fill the subloop that encloses it: that subloop becomes a row of slots that all play the focused passage. It SHALL act only when the focus lines up, which is when its length divides the length of the enclosing subloop and it starts at a multiple of its length inside it. Otherwise nothing SHALL change and the panel SHALL say why. Undo SHALL restore what was there.

#### Scenario: A beat fills its bar
- **WHEN** a part is a one-bar cell with other notes in each beat, the focus is its second beat, and Repeat is used
- **THEN** all four beats play what the second beat had, and a later change to one beat is heard in all four

#### Scenario: A focus that does not line up
- **WHEN** the focus is beats 2 and 3 of a one-bar cell and Repeat is used
- **THEN** nothing changes and the panel says that the passage does not divide the bar

#### Scenario: Undo
- **WHEN** undo is used after Repeat
- **THEN** each beat has its own notes again

### Requirement: Vary one repeat

Only here SHALL give the focused passage its own copy of what it plays, so that later changes there are heard nowhere else, and changes elsewhere are not heard there. If the part is shorter than the pattern and the focus is in a later repeat of it, the part SHALL first become a row of its repeats up to the end of the pattern. A cell SHALL be cut only by a focus that lines up. Undo SHALL restore what was there.

#### Scenario: A fill in the last bar
- **WHEN** the drums are a one-bar cell, another track is eight bars long, the focus is bar 8, Only here is used and a snare is added
- **THEN** the drum part is eight bars long, only bar 8 has the snare, and a change in bar 1 is heard in bars 1 to 7

#### Scenario: One of four
- **WHEN** a row has four slots of one cell, the focus is the third, Only here is used and a note is removed there
- **THEN** the first, second and fourth still play the note

#### Scenario: Nothing to separate
- **WHEN** Only here is used on a passage that plays a subloop used nowhere else
- **THEN** nothing changes

### Requirement: Double a part

Double SHALL make the selected track's part twice as long, as a row of two slots that both play what the part was. A part SHALL NOT become longer than 64 bars: then nothing SHALL change and the panel SHALL say why.

#### Scenario: Doubling
- **WHEN** a one-bar part is doubled and a note is added in its first bar
- **THEN** the part is two bars long and the note plays in both

#### Scenario: Too long
- **WHEN** a part of 64 bars is doubled
- **THEN** nothing changes and the panel names the limit

### Requirement: A new part is as long as the focus

Recording or Capture on a track whose part is empty SHALL make a cell as long as the focus. With the focus open it SHALL be as long as the pattern, or one bar if every part is empty.

#### Scenario: A two-bar part in an eight-bar pattern
- **WHEN** the focus is bars 3 and 4 of an eight-bar pattern, notes are recorded on an empty track, and the focus is opened
- **THEN** the track's part is two bars long and plays four times in each pass of the pattern

### Requirement: Slots shift along the scale

A slot on a synth track SHALL be able to play its subloop shifted by -14 to 14 steps of the project's scale. A note outside the scale SHALL move by as many semitones as the scale note below it. In the view of a row, holding a slot's pad and turning the selector SHALL set its shift. Slots of drum tracks SHALL NOT shift.

#### Scenario: A bass figure that moves
- **WHEN** a cell has C, E flat and G in C minor, and a row plays it in one slot as it is and in a second slot shifted by 2
- **THEN** the second slot plays E flat, G and B flat, and a note added to the cell is heard in both slots at each slot's pitch

#### Scenario: Shifting by hand
- **WHEN** a slot's pad is held and the selector is turned up by one
- **THEN** that slot plays one scale step higher from its next start, and the other slots are unchanged

### Requirement: Shapes play chords

A cell on a synth track SHALL be able to be a shape, whose notes are chord steps and not pitches. A slot that plays a shape SHALL have a chord of 1 to 8 notes. Chord step 1 SHALL be the lowest note of the chord, and steps past its last note SHALL go on an octave higher. While keys are held on that track, the shape SHALL play the held notes in place of the slot's chord.

#### Scenario: One shape over two chords
- **WHEN** a shape has chord steps 1, 2, 3 and 4, and two slots play it with the chords A C E and F A C
- **THEN** the first plays A, C, E and the A above, and the second plays F, A, C and the F above

#### Scenario: Refining the shape
- **WHEN** a chord step of the shape is moved to another step of the bar
- **THEN** both chords play the new rhythm

#### Scenario: Held keys
- **WHEN** G, B and D are held on the keyboard while the shape plays, and are then released
- **THEN** the shape plays G, B and D while they are held, and the slot's chord again afterwards

### Requirement: Shapes and chords by hand

While the focus is a shape, the pads in Synth mode SHALL play and record chord steps, the lower row being steps 1 to 8. In the view of a row, hitting a slot's pad while keys are held SHALL give the slot those notes as its chord. A control on the panel SHALL turn an empty cell into a shape.

#### Scenario: Setting a chord
- **WHEN** A, C and E are held on the keyboard and the pad of a slot that plays a shape is hit
- **THEN** that slot's chord is A, C and E

#### Scenario: Playing a shape in
- **WHEN** the focus is an empty shape, record is on, and the first three pads of the lower row are hit on three beats
- **THEN** the shape has chord steps 1, 2 and 3 on those beats

### Requirement: The pads show the structure

In Steps mode, while the focus is a row, the pads SHALL show its first 16 slots in order. Slots that play the same subloop SHALL have the same colour, and slots that play another SHALL have another. Hitting a slot's pad without holding keys SHALL focus on that slot. While the focus is a cell or part of one, the pads SHALL show its steps. The panel SHALL show the same, with the names of the subloops.

#### Scenario: Seeing the odd one out
- **WHEN** the focus is a row whose first three slots play one cell and whose fourth plays another
- **THEN** the first three pads have one colour, the fourth has another, and the other pads are dark

#### Scenario: Zooming in with a pad
- **WHEN** the fourth pad is hit in that view
- **THEN** the focus is the fourth slot and the pads show its steps

### Requirement: Subloops in project files

A project file SHALL list each subloop of a track once, by name, and each pattern SHALL name the subloop that is a track's part. A part that is one cell used once SHALL be written as steps in its pattern, as before. The time signature and the focus SHALL be saved. A file SHALL be refused, with a message naming the subloop, if it names one that is missing, has one that contains itself, nests more than 8 levels or makes a part longer than 64 bars.

#### Scenario: Save and open
- **WHEN** a project with nested rows, shifts, shapes with chords and a focus is saved and opened, and a shared cell is then changed
- **THEN** it plays as before, has the same focus, and the change is heard everywhere the cell is used

#### Scenario: A file from before subloops
- **WHEN** a project saved before subloops is opened and saved
- **THEN** it plays as before and the saved file is the same as the one opened

#### Scenario: Written by hand
- **WHEN** a file gives a track one cell named groove and a part that is a row of groove three times
- **THEN** the part is three times as long as the cell and plays it three times

#### Scenario: A subloop that contains itself
- **WHEN** a file has a row that plays itself, directly or through another row
- **THEN** it is refused with a message naming that subloop
