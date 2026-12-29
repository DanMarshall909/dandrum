## MODIFIED Requirements

### Requirement: Unconnected inputs read defaults

An unconnected control input port SHALL produce its effective default value on every channel: the node's declared default, unless overridden by the instantiating definition or by a preset targeting a root port alias.

#### Scenario: Unconnected input uses declared default

- **WHEN** a node's control input port has no incoming connection and no override
- **THEN** rendering SHALL use the port's declared default value

#### Scenario: A default fills every channel

- **WHEN** an unconnected control input port has two channels and a default of -0.25
- **THEN** both channels SHALL read -0.25

#### Scenario: Instance override replaces default

- **WHEN** a node declaration overrides a control input port's default value
- **THEN** rendering SHALL use the override, and a later incoming connection to that port SHALL take precedence over both

#### Scenario: Override of unknown port is rejected

- **WHEN** a node declaration overrides a default for a port the referenced definition does not declare
- **THEN** validation SHALL fail with a structured diagnostic naming the unknown port
