## MODIFIED Requirements

### Requirement: Composite parameter exposure

Defined module definitions SHALL expose tunable values as public control input ports with default values. Instantiating graphs tune a defined module by overriding port defaults or connecting cables to those ports; there SHALL be no separate parameter-binding concept.

#### Scenario: Public control port carries a default

- **WHEN** a defined module declares a public control input port with a default value mapped to internal ports
- **THEN** an instance with no override and no incoming cable SHALL render using that default

#### Scenario: Outer module default replaces the inner one

- **WHEN** a defined module maps a public control port with a default to a control port of another defined module, whose own default differs
- **THEN** the outer default SHALL apply to the mapped internal ports
- **AND** ports that the outer module does not map SHALL keep the inner module's defaults

#### Scenario: Instance overrides a public port default

- **WHEN** a module instance overrides a defined module's public control port default
- **THEN** expansion SHALL apply the override to the mapped internal ports

#### Scenario: Undeclared override rejected

- **WHEN** a module instance overrides a port the defined module does not declare
- **THEN** validation SHALL report a structured diagnostic
