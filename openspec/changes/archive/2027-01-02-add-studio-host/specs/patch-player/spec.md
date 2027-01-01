## MODIFIED Requirements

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
