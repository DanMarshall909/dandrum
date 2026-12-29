## ADDED Requirements

### Requirement: A connected sidechain drives the dynamics processor

In the feed-forward topology, a `dynamics-processor` whose `sidechain_in` is fed by a module or the host, directly or through the ports of enclosing definitions and voices, SHALL measure that level on every frame, silence included. An unfed `sidechain_in` SHALL measure its default (the default of the voice's port, if it is mapped to one), or the audio input when that default is 0.0. The feedback topology measures the module's own output and SHALL ignore the sidechain.

#### Scenario: A silent sidechain does not compress

- **WHEN** audio far above the threshold passes a feed-forward `dynamics-processor` whose connected `sidechain_in` carries 0.0
- **THEN** the output SHALL equal the audio input

#### Scenario: An audible sidechain compresses

- **WHEN** the connected `sidechain_in` carries 1.0 over the default threshold of −56 dB
- **THEN** the audio SHALL be reduced to below 0.1 in magnitude

#### Scenario: A voice's sidechain port without a cable is no sidechain

- **WHEN** a `poly` voice, nested or not, maps an input port to `sidechain_in` and no cable feeds that port
- **THEN** the audio SHALL be compressed by its own level
- **AND** when a cable feeds that port 0.0 the output SHALL equal the audio input

#### Scenario: An unfed sidechain reads its default

- **WHEN** no module or host feeds a `sidechain_in` whose default is 1.0
- **THEN** the output SHALL equal the one with 1.0 connected

#### Scenario: A feedback compressor ignores the sidechain

- **WHEN** `topology` is `feedback` and the connected `sidechain_in` carries 0.0
- **THEN** the output SHALL equal the one without a connection
