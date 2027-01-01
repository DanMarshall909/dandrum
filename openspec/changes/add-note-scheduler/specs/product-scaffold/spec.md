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

### Requirement: The starter app plays a bar in time
The starter app's page SHALL include a row of steps that plays one bar in a loop through the scheduler, written with the look-ahead helper, with Play, Stop and tempo. Its browser preview SHALL show the row and say that it is silent.

#### Scenario: Programming a bar on the page
- **WHEN** steps 1 and 3 are turned on and Play is pressed in the running app
- **THEN** a note starts on beats 0 and 2 of every bar, each on its frame

#### Scenario: Changing a step while it plays
- **WHEN** a step is turned on while the bar loops
- **THEN** it plays from the next bar at the latest
