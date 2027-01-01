# product-scaffold Specification

## Purpose

Create a new instrument, effect or app product inside the Dandrum repository from a name and a kind, so that it builds,
launches and passes its checks before anyone edits it by hand.

## Requirements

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

### Requirement: Refusing a product it cannot create safely
The command SHALL refuse, and change nothing, when the name is not lower-case words joined by hyphens, when a product,
build target, demo or plugin code of that name already exists, or when the kind is unknown. The refusal SHALL say which
rule was broken and what to pass instead.

#### Scenario: A name already in use
- **WHEN** the command is run with the name of an existing product or demo
- **THEN** it exits with a failure that names the existing product
- **AND** no file is created or changed

#### Scenario: A name that is not a domain-style identifier
- **WHEN** the command is run with a name containing upper-case letters, spaces or underscores
- **THEN** it exits with a failure that states the allowed form
- **AND** no file is created or changed

#### Scenario: A failure part of the way through
- **WHEN** the command fails after it has started writing
- **THEN** the product folder and every registration it had added are removed
- **AND** the repository is as it was before the command ran

### Requirement: A product holds no host code
A scaffolded product SHALL consist of a patch, an optional screen page, an optional binding declaration, an optional
Rust core and a product declaration. It SHALL NOT contain plugin-format, window, audio-device or MIDI-device code.
Those SHALL come from Dandrum through the product declaration.

#### Scenario: What a generated instrument contains
- **WHEN** an instrument is scaffolded
- **THEN** its folder contains no plugin, window or device source, and its only C++ is the host test that checks the built plugin
- **AND** its product declaration names its title, its kind, its plugin code, its patch and its screen

#### Scenario: Dandrum changes underneath a product
- **WHEN** Dandrum's plugin or window code changes and the repository is rebuilt
- **THEN** every scaffolded product is built with the changed code without regenerating it

### Requirement: Generated parts are regenerated, not edited
Each file of a product SHALL be either hand-owned or generated. A generated file SHALL say so in its first lines and
SHALL be reproducible from the product's declarations alone. The command SHALL regenerate the generated files of one
product or of all products, including the product's registrations, and SHALL NOT change a hand-owned file.

#### Scenario: Changing a product's title
- **WHEN** the title in a product's declaration is edited and the product is regenerated
- **THEN** its build file, its page's product details and its demo entry show the new title, and its README row
  shows its description as declared
- **AND** its patch, its page sources and its Rust implementation are unchanged

#### Scenario: Dandrum changes what it generates
- **WHEN** a template for a generated file changes and all products are regenerated
- **THEN** every product's copy of that file matches the new template
- **AND** no hand-owned file of any product is changed

#### Scenario: A generated file is edited by hand
- **WHEN** a generated file of a product differs from what its declarations generate
- **THEN** the repository's checks fail, name the file, and state the command that regenerates it

#### Scenario: Regenerating twice
- **WHEN** a product is regenerated and then regenerated again
- **THEN** the second run changes no file

#### Scenario: A hand-owned file in the way
- **WHEN** regeneration would write to a path that holds a file not marked as generated
- **THEN** it refuses, names the file, and changes nothing

### Requirement: Adding to an existing product
The command SHALL add a call, an event, a control, a screen or a Rust core to an existing product. It SHALL print
every file it created and changed, and SHALL leave the product building once any new implementation file is filled
in. It SHALL refuse, and change nothing, when the product does not exist or already has a thing of that name.

#### Scenario: Adding a call
- **WHEN** a call with named, typed, limited parameters is added to a product
- **THEN** the product's binding declaration lists the call and its generated files offer it to the page
- **AND** a new implementation file and a failing test for the call exist, and the output names both

#### Scenario: Adding a control
- **WHEN** a control input of the product's patch is added as a control
- **THEN** the product exposes it to a host as a parameter named for the port
- **AND** the product's starter screen shows a control for it without a change to the page's sources

#### Scenario: A control the patch does not have
- **WHEN** a control is added for a port the product's patch does not declare
- **THEN** the command refuses, lists the patch's control inputs, and changes nothing

#### Scenario: Adding a screen later
- **WHEN** a screen is added to a product that was created without one
- **THEN** the product has the starter screen and its declaration names it

#### Scenario: A name already in the product
- **WHEN** a call, event or control is added under a name the product already uses
- **THEN** the command refuses, names the existing entry, and changes nothing

### Requirement: Adding never rewrites hand-owned work
Adding to a product SHALL change only the product's declarations and generated files, and SHALL create hand-owned
files only where none exists. It SHALL NOT edit an existing hand-owned file.

#### Scenario: Adding a second call
- **WHEN** a call is added to a product whose earlier call has a hand-written implementation
- **THEN** the earlier implementation file is byte-for-byte unchanged

### Requirement: A product records what generated it
A product SHALL record the version of the scaffold that last generated it. Regenerating SHALL update that record. The
command SHALL refuse to regenerate or add to a product recorded with a newer version than its own, and SHALL say
which version is needed.

#### Scenario: Regenerating with a newer scaffold
- **WHEN** a product recorded with an older version is regenerated
- **THEN** its generated files match the current templates and its record shows the current version

#### Scenario: An older scaffold meets a newer product
- **WHEN** the command is asked to change a product recorded with a newer version than its own
- **THEN** it refuses, states both versions, and changes nothing

### Requirement: An instrument or effect is a plugin of its own
A scaffolded `instrument` SHALL build as an instrument plugin and a scaffolded `effect` as an audio effect plugin, each
with a standalone form. Each SHALL appear to a host under the product's own title and plugin code, take its sound from
the product's patch, and save and restore its control values with the host's project.

#### Scenario: The starter instrument makes sound
- **WHEN** the scaffolded instrument is loaded in a host and sent a note
- **THEN** its output matches the known rendered waveform of its starter patch

#### Scenario: The starter effect changes sound
- **WHEN** the scaffolded effect is loaded in a host and given a known input signal
- **THEN** its output matches the known rendered waveform of its starter patch for that input

#### Scenario: A product is told apart in a host
- **WHEN** two scaffolded instruments are scanned by a host
- **THEN** each is listed under its own title and neither replaces the other

### Requirement: An app is a window of its own
A scaffolded `app` SHALL build as a standalone program that opens the audio and MIDI devices, plays the product's
patch, and shows the product's screen as its window. It SHALL start and stop without a host.

#### Scenario: The starter app plays a note from its screen
- **WHEN** the scaffolded app is running and its screen starts a note
- **THEN** the app's patch sounds that note
- **AND** the note ends when the screen ends it or stops answering

### Requirement: A starter screen that plays
A scaffolded product SHALL include a screen page that shows the product's title, plays a note through the product and
shows whether the product is connected. The page SHALL also open in a browser without the product, where it SHALL be
silent and say so.

#### Scenario: Previewing the screen in a browser
- **WHEN** the product's page is opened in a browser without the product
- **THEN** the page loads, states that it is a silent preview, and its controls do not fail

#### Scenario: A build without a browser
- **WHEN** the repository is configured without browser support
- **THEN** a scaffolded instrument or effect still builds and plays, with Dandrum's generic controls in place of its
  screen

### Requirement: A product is registered everywhere it must be
The command SHALL register a product in the build, in the `./demo` catalog and in the README's demo list. The
repository SHALL fail its checks when a product folder is not registered, or a registration names a product folder
that does not exist.

#### Scenario: Launching a new product
- **WHEN** a product has been scaffolded and `./demo <name>` is run
- **THEN** the launcher prepares and starts that product

#### Scenario: A product folder that is not registered
- **WHEN** a product folder exists that the build or the demo catalog does not name
- **THEN** the inventory check fails and names the folder and the missing registration

### Requirement: The templates cannot drift from tested products
The repository SHALL keep one scaffolded reference product of each kind, built and tested with everything else.
Scaffolding again under a reference product's name SHALL reproduce its files exactly, and the checks SHALL fail when
it does not.

#### Scenario: A template is edited without its reference product
- **WHEN** a template changes and the reference product is not regenerated
- **THEN** the template check fails and names the first file that differs

### Requirement: A page's built files are current
The repository SHALL fail its checks when the built files of a product's page, or of the groovebox page, were made
from sources other than the ones present.

#### Scenario: A page source changes without a build
- **WHEN** a page's source file is changed and its built files are not rebuilt
- **THEN** the check fails, names the page, and states the command that rebuilds it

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
