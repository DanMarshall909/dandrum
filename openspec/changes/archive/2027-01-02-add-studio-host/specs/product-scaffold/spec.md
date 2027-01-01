## MODIFIED Requirements

### Requirement: Scaffolding a product
The repository SHALL provide a command that creates a product from a kind and a name. The kinds SHALL be `instrument`,
`effect`, `app` and `studio`. A `studio` is made at a path outside the repository and is not a product in it. The command
SHALL print every file it created and every file it changed, and the one command that launches what it made.

#### Scenario: A new instrument
- **WHEN** the command is run with kind `instrument` and a name that is not in use
- **THEN** a folder for that product exists holding a patch, a screen page, a product declaration and a README
- **AND** the output lists each created and changed file and the `./demo` command for the product

#### Scenario: Listing without writing
- **WHEN** the command is run with the dry-run option
- **THEN** it prints the files it would create and change
- **AND** no file in the repository is created or changed

#### Scenario: A new studio
- **WHEN** the command is run with kind `studio` and an empty path outside the repository
- **THEN** the output lists each created file and the `./demo studio` command for that path
- **AND** no file in the repository is created or changed

## ADDED Requirements

### Requirement: Scaffolding a studio
`./scaffold new studio` SHALL make a studio folder at a path outside the repository, as a git repository with one version recorded. The new studio SHALL open in the host and play with no further step. It SHALL refuse a path that exists and is not empty, or that is inside the repository, and SHALL say why.

#### Scenario: A new studio opens and plays
- **WHEN** a studio is scaffolded at an empty path and opened in the host
- **THEN** its window shows, its test sound's notes start on their frames, and its folder has one recorded version and nothing unsaved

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
A new studio SHALL hold, in its own repository, the instructions an agent needs to change it: the folder's layout, the hooks, the bindings, the worked examples, how to check a change with the render and the log, and how to save. The scaffold SHALL write the guide once and SHALL never overwrite it. The copy the scaffold writes from SHALL be tested against the host.

#### Scenario: A cloned studio
- **WHEN** a studio is cloned to another folder
- **THEN** the guide and its examples are in the clone, and the clone renders the same as the original

#### Scenario: The owner changes the guide
- **WHEN** the owner edits the guide and the scaffold is then run again on that path
- **THEN** the scaffold refuses the path and the guide is as the owner left it
