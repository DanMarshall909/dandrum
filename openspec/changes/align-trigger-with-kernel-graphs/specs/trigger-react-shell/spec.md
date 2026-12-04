## ADDED Requirements

### Requirement: Curated controls and routing are capability-driven

Trigger's curated Voice, Layers, Modulation, Routing, and Effects panels SHALL bind controls, available module/processor choices, and output/send bus lists from adapter capability and parameter metadata rather than hardcoded `rev`/`dly` bus lists, fixed processor tables, or string-split parameter identifiers. Controls or actions whose capability is absent in the connected adapter SHALL be disabled or annotated with the capability reason rather than simulated as accepted.

#### Scenario: Routing panel displays discovered named buses dynamically
- **WHEN** the active patch declares a valid named output bus beyond `rev` and `dly`
- **THEN** the Routing workspace and bus selector SHALL display the discovered bus, its channel configuration, and its feeding nodes without modifying UI routing code

#### Scenario: Curated controls render unit, domain, and timing from parameter metadata
- **WHEN** the Voice or Sample workspace renders controls from a connected adapter's parameter metadata
- **THEN** each control SHALL format, parse, step, and report its update timing (`live`, `next_event`, or `preparation`) from the descriptor metadata and SHALL disable unsupported capabilities with an explanation
