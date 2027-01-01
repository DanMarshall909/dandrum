## Purpose

Specify the Patch Player plugins, which play any patch file in a host.

## Requirements

### Requirement: The Patch Player plays any live patch in a host

The Patch Player SHALL be built as an instrument, `Dandrum Patch Player`, and an audio effect, `Dandrum Patch Player FX`.
Each SHALL take its whole sound from one patch file and start with a built-in starter patch.

#### Scenario: A host loads the built plugins

- **WHEN** a VST3 host loads either bundle and plays its starter patch
- **THEN** the plugin SHALL offer 32 knobs named after the patch's controls, make sound, and save and restore its state

#### Scenario: Notes play the patch

- **WHEN** the host sends a note to a patch with an event input
- **THEN** the note SHALL start at its frame and end with its note off, or with an all notes off message

#### Scenario: A patch cannot be loaded

- **WHEN** a file is missing, is invalid, or uses modules that cannot play live
- **THEN** the current patch SHALL play on and the plugin SHALL show the reason

### Requirement: Control inputs bind to host sources

Each control input of the patch SHALL be drivable by one of 32 automatable knobs, a MIDI controller, pitch bend or
channel pressure, or stay at its default. A source SHALL cover the port's range from end to end, logarithmically when
the range is positive and spans a factor of 100 or more.

#### Scenario: A knob drives a control input

- **WHEN** a patch with control inputs is opened
- **THEN** each input SHALL take the next free knob, which starts at the port's default, resets to it in the host, takes
  the port's name, and shows and sets values in the port's range

#### Scenario: MIDI drives a control input

- **WHEN** a control input is bound to a controller, pitch bend or pressure
- **THEN** it SHALL hold its default until the first message, then move to each value from that message's frame

### Requirement: A control input is set from a frame
A control input SHALL be settable by its name from a given frame of a block, and SHALL then move to the value as it does for a knob. Given a length, it SHALL instead move evenly over that length from the value it was last sent to, and SHALL stay where it is from a frame on which the ramp is ended. It SHALL keep its value until a knob or another bound source moves it. A name the patch does not have, or a value outside the input's range, SHALL be refused with a message naming it and what the patch accepts.

#### Scenario: Set in the middle of a block
- **WHEN** a control is set from frame 300 of a block of 512
- **THEN** it has its old value up to frame 299, and reaches the new value within 10 ms after frame 300

#### Scenario: A ramp
- **WHEN** a control at 0 is set to 1 from frame 0 with a length of 48,000 frames
- **THEN** it is 0.5 at frame 24,000 and 1 at frame 48,000, across blocks

#### Scenario: A jump and a ramp on one frame
- **WHEN** a control at 2 is set to 0 from frame 300, and from the same frame to 1 with a length of 4,800 frames
- **THEN** it is on the line from 0 to 1 within 10 ms after frame 300, and no frame makes a click

#### Scenario: A ramp is ended
- **WHEN** a control ramps from 0 to 1 over 48,000 frames and the ramp is ended from frame 24,000
- **THEN** the control stays at 0.5

#### Scenario: A knob takes over
- **WHEN** a control was set from a frame and its knob is then turned
- **THEN** the control follows the knob

#### Scenario: An unknown control
- **WHEN** a control is set by a name the patch does not have
- **THEN** it is refused with a message naming the control and listing the patch's controls, and nothing changes

### Requirement: Outputs and audio inputs bind to the host

Audio inputs SHALL read the main input, the sidechain or silence. Audio outputs SHALL reach the main output, one side of
it, one of three auxiliary outputs, or nothing. Each control output SHALL show its value and MAY be sent as a MIDI
controller.

#### Scenario: Audio ports are routed

- **WHEN** a patch has two audio inputs, or one named `sidechain`
- **THEN** the plugin SHALL read the main input and the sidechain, and each audio port SHALL be movable to another bus

#### Scenario: A control output sends MIDI

- **WHEN** a control output is bound to a controller
- **THEN** the plugin SHALL send its value, limited to 0 to 1, when the 7-bit value has changed, checked every 64 frames

### Requirement: Saving the patch file reloads it

The plugin SHALL reload its file when it is saved, unless automatic reload is off, and SHALL keep bindings by port name.

#### Scenario: A saved edit is heard

- **WHEN** the open file is saved with a change
- **THEN** the new version SHALL play, ports that remain SHALL keep their bindings, and new control inputs SHALL take
  free knobs at their defaults

#### Scenario: A saved edit is broken

- **WHEN** the open file is saved with a mistake
- **THEN** the last good version SHALL play on with the error shown, until a corrected file is saved

#### Scenario: Another file fails to open

- **WHEN** a file fails to open while another one plays
- **THEN** both SHALL be followed, and the next to be saved in working order SHALL play

### Requirement: Projects restore the patch

The plugin's saved state SHALL hold the file's path, the text of the patch, the knob values and all bindings.

#### Scenario: A project is opened again

- **WHEN** a host restores saved state
- **THEN** the plugin SHALL load the file, or the saved text with a message when the file is missing or broken

#### Scenario: A patch needs the project's sample rate

- **WHEN** a host restores a patch that loads only at one sample rate, and then announces that rate
- **THEN** the patch SHALL load

#### Scenario: Neither the file nor the saved text loads

- **WHEN** a restored patch cannot be loaded at all, for example because a sample is missing
- **THEN** saving the project SHALL keep its saved state unchanged until a patch loads

### Requirement: The audio callback is realtime safe

The audio callback SHALL NOT allocate, block or read files, and SHALL render blocks of any size.

#### Scenario: A block is rendered with MIDI

- **WHEN** a block carries notes, controllers and system exclusive data
- **THEN** the callback SHALL allocate nothing

#### Scenario: A block is longer than announced

- **WHEN** a host sends more frames than it announced
- **THEN** every frame SHALL be rendered and MIDI SHALL keep its timing
