## ADDED Requirements

### Requirement: Scaffolding a studio
`./scaffold new studio` SHALL make a studio folder at a path outside the repository, as a git repository with one version recorded. The new studio SHALL open in the host and play with no further step. It SHALL refuse a path that exists and is not empty, or that is inside the repository, and SHALL say why.

#### Scenario: A new studio opens and plays
- **WHEN** a studio is scaffolded at an empty path and opened in the host
- **THEN** its window shows, its test sound plays, and its folder has one recorded version and nothing unsaved

#### Scenario: A path inside the repository
- **WHEN** a studio is scaffolded at a path inside Dandrum's repository
- **THEN** it is refused with a message that a studio belongs in the musician's own folder, and nothing is written

### Requirement: The starter studio is a diagnostics window
A new studio's window SHALL show the audio output and input with the input's level, the MIDI inputs with the last message of each, the transport with its late count, and a button that plays a test sound. The test sound SHALL be a short phrase from the script's span hook on a track whose patch is a simple synth with a delay.

#### Scenario: Everything is connected
- **WHEN** a new studio runs with a sound card and a MIDI keyboard
- **THEN** its window names both, and shows a key's message when the key is pressed

#### Scenario: The test sound
- **WHEN** the test sound is played
- **THEN** its notes start on their frames, the position moves in the window, and the late count stays 0

#### Scenario: The delay is heard
- **WHEN** one note of the test sound has ended and its release is over
- **THEN** its echo sounds again after the delay's time, quieter than the note

#### Scenario: Nothing is connected
- **WHEN** a new studio runs with no sound card
- **THEN** its window says that there is no audio output and why

### Requirement: The starter's example is removed by deleting its folder
Everything of a new studio's example SHALL be in one folder, used through one line each in `studio.yaml`, the script and the page. With the folder and those lines removed the studio SHALL open with an empty window and no message. The host SHALL NOT name anything in the example.

#### Scenario: Deleting the example
- **WHEN** the example's folder and its lines are removed from a new studio
- **THEN** the studio opens, its window is empty, and no message is shown

#### Scenario: A line left behind
- **WHEN** the example's folder is removed but its line in the script is left
- **THEN** every window names the script and the missing file

### Requirement: A studio carries its own guide
A new studio SHALL hold, in its own repository, the instructions an agent needs to change it: the folder's layout, the hooks, the worked examples, how to check a change with the render and the log, and how to save. The guide SHALL be the studio owner's to change, and nothing SHALL overwrite it. The copy the scaffold writes from SHALL be tested against the host.

#### Scenario: A forked studio
- **WHEN** a studio is cloned to another computer that has the host but not Dandrum's repository
- **THEN** an agent given only that folder finds the guide and the examples in it

#### Scenario: The owner changes the guide
- **WHEN** the owner edits the guide and later runs the scaffold's checks
- **THEN** the guide is as the owner left it
