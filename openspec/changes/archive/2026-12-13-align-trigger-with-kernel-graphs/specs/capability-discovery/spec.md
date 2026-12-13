## ADDED Requirements

### Requirement: Shared parameter and bus capability metadata

Capability discovery SHALL expose unified parameter metadata for each declared public parameter (`id`, `host_slot`, `name`, `value_type` and `enum_values` where applicable, `unit`, `domain`/`scaling`, `bounds`/`default`/`step`, `edit_scope`, `automation`/`modulation`/`preset` eligibility, and `update_timing` as `live`, `next_event`, or `preparation`) alongside root named-bus metadata (`name`, `direction`, `signal_type`, `channels`) and adapter feature availability in one shared schema, without inspecting or mutating realtime render state.

#### Scenario: Querying parameter and bus capability metadata
- **WHEN** a host or Trigger adapter queries capability discovery for an instrument patch
- **THEN** it SHALL receive complete parameter presentation/timing/slot/eligibility metadata and all declared root named buses with their exact channel counts from metadata alone without instantiating an audio renderer

#### Scenario: Legacy patch without explicit extended metadata derives safe defaults
- **WHEN** discovery inspects an existing kernel patch whose `preset_surface` entries omit extended presentation or slot attributes
- **THEN** discovery SHALL project deterministic metadata from the mapped kernel port definitions and compatibility slot table without altering audio behavior
