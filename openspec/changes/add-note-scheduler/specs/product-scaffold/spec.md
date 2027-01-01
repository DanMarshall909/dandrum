## ADDED Requirements

### Requirement: An app shows its page from a dev server
Started with `--dev`, a scaffolded app SHALL show its page from the product's dev server on this computer in place of its built files, with its calls and events working and real audio, so that a saved change to the page shows without a build. Without `--dev` it SHALL show only its built files. An address that is not this computer's SHALL be refused.

#### Scenario: A change while it plays
- **WHEN** the app runs with `--dev` and the page's source is saved with a change
- **THEN** the app shows the change without a build or a restart, and goes on playing

#### Scenario: No dev server
- **WHEN** the app is started with `--dev` and no dev server answers
- **THEN** it says so, names the command that starts one, and shows its built files

#### Scenario: Another computer
- **WHEN** the app is given a dev address on another computer
- **THEN** it refuses the address and shows its built files

### Requirement: An app's screen can see its devices
An app's screen SHALL have built-in calls to read the audio output and input (name, sample rate, block size, channels and the input's level) and the names of the MIDI inputs, an event when they change, and an event for each MIDI message received. With no device the answer SHALL say so and the calls SHALL NOT fail. A page SHALL only read them.

#### Scenario: Reading the devices
- **WHEN** a page reads the devices of an app running on a sound card at 48 kHz with one MIDI keyboard
- **THEN** the answer names the sound card, its 48,000 Hz and its block size, and the keyboard

#### Scenario: A key on a MIDI keyboard
- **WHEN** a key is pressed on a MIDI input
- **THEN** the page is told the input's name and the message, and the app's patch sounds the note

#### Scenario: No sound card
- **WHEN** the app could open no audio device
- **THEN** the answer gives the reason and no device, and the page still loads

### Requirement: The starter app is a diagnostics window
The starter app's page SHALL show whether it is connected, the audio output and input with the input's level, the MIDI inputs with the last message of each, the transport with its late count, and a button that plays a test sound: a short phrase through the scheduler, written with the look-ahead helper. Its browser preview SHALL show the same and say that it is silent.

#### Scenario: Everything is connected
- **WHEN** the starter app runs with a sound card and a MIDI keyboard
- **THEN** its window names both, and shows a key's message when the key is pressed

#### Scenario: The test sound
- **WHEN** the test sound is played in the running app
- **THEN** its notes start on their frames, the position moves on the page, and the late count stays 0

#### Scenario: Nothing is connected
- **WHEN** the starter app runs with no sound card
- **THEN** its window says that there is no audio output and why, and the test sound's button says it cannot be heard
