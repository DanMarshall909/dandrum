## Purpose

Align Trigger's instrument, voice, layer, modulation, routing, parameter, bus, and state model with Dandrum's unified kernel `GraphDefinition` and `poly` architecture.

## Requirements

### Requirement: Trigger projects onto standard kernel graph definitions

Trigger SHALL represent instruments, groups, parallel voice sources, `poly` regions, modules, cables, and named output buses as standard kernel `GraphDefinition` structures without introducing sampler-only engine containers or a graph-wide voice allocator. Non-DSP Trigger UI curation hints SHALL live under `metadata.trigger` inside the patch YAML, SHALL be ignored by DSP/flattening validation, and SHALL be excluded from preset files. A voice `GraphDefinition` wrapped by `poly` SHALL support parallel signal paths (such as a sample player and an oscillator summed into a mixer). Multiple `poly` regions in one patch SHALL retain independent voice pools, limits, and allocation policies. Modules inside a `poly` region SHALL maintain per-voice state, while shared modules outside `poly` SHALL execute once per block and reach voices only through explicit `poly` input ports. Preparation SHALL reject invalid port signal types, mismatched channel counts, single-source multiplicity violations, illegal cycles lacking `feedback_delay`, or direct cables crossing a `poly` boundary with structured diagnostics before publication.

#### Scenario: Sample plus oscillator parallel path compiles in one voice definition
- **WHEN** a Trigger patch declares a voice `GraphDefinition` with a sample player and an oscillator routed in parallel into an `audio_mixer` inside one `poly` region
- **THEN** validation and flattening SHALL succeed using ordinary kernel primitives and typed cables with no sampler-specific container, and rendering a note SHALL produce the combined signed audio of both sources

#### Scenario: Two sibling poly regions remain independent
- **WHEN** a patch contains two sibling `poly` regions with distinct voice limits and allocation policies receiving separate note streams
- **THEN** each `poly` region SHALL allocate, steal, and retire its own voice pool independently and per-voice modulator state in one region SHALL not affect the other

#### Scenario: Shared and per-voice instances follow poly boundary ownership
- **WHEN** a patch places one modulator inside a `poly` region and one shared modulator outside `poly` connected through a `poly` control input
- **THEN** two simultaneous notes SHALL keep independent state for the per-voice modulator while reading the single shared modulator output

#### Scenario: Invalid cable or poly boundary violation fails preparation
- **WHEN** a structural edit connects incompatible signal types, mismatched channel counts, two sources to a single-source input, a cycle without `feedback_delay`, or a direct cable bypassing a `poly` output boundary
- **THEN** preparation SHALL reject the edit with a diagnostic identifying the invalid port or boundary and SHALL leave the accepted patch unchanged

### Requirement: Scoped stable identities and template provenance decouple from display names

Every Trigger-projected module, port, `poly` region, layer parameter, assignment, and named bus SHALL carry a canonical scoped stable identity independent of its mutable display `name` and independent of display-text parsing. Curated template entities (including voice-amplitude assignments and per-layer modulation targets required by #9) SHALL record structural `template_id` and `template_role` provenance. Renaming an instrument, group, module, layer, modulator, or bus SHALL change only display metadata and SHALL preserve canonical identities, cables, modulation destinations, preset targets, and host parameter slots. Existing historic mock patches and the 23 established `dandrum.trigger.advanced-drums.v1` public parameters SHALL migrate deterministically with their stored values and established native slots preserved.

#### Scenario: Renaming entities preserves canonical identities and bindings
- **WHEN** a user renames a module, layer, modulator, or named bus in an accepted patch
- **THEN** its canonical scoped identity, template provenance, incoming/outgoing routes, preset bindings, and host parameter slot SHALL remain unchanged

#### Scenario: Legacy mock and established native identifiers migrate cleanly
- **WHEN** a historic mock patch using fixed IDs (`Amp envelope`, `Amp gain`, `rev`, `dly`) or an existing `dandrum.trigger.advanced-drums.v1` patch is projected
- **THEN** canonical scoped identities and template provenance SHALL resolve deterministically, stored parameter values SHALL remain intact, and the 23 established native parameter slots (`0x1001` through `0x5005`) SHALL retain their exact slot assignments

### Requirement: Capabilities and arbitrary named buses are discovered from metadata

Trigger SHALL discover available module types (primitives and loaded defined modules), public parameters, named output/input buses, channel counts, and adapter feature availability from engine capability metadata rather than hardcoded processor, module, or `rev`/`dly` send tables. Adding any valid named bus with any valid channel count to the root graph SHALL make that bus discoverable and routable without changing UI routing source code. Unsupported module types, bus configurations, or editing operations SHALL be reported as unavailable with an explanation rather than simulated as accepted.

#### Scenario: Additional valid named bus is discovered and routable without UI code edits
- **WHEN** a patch declares a valid root audio output bus other than `rev` or `dly` (such as `perc_aux`) alongside `master`
- **THEN** capability discovery SHALL expose the additional bus with its name and channel count, Trigger's routing view SHALL list and allow routing to it without UI routing code changes, and kernel rendering SHALL write routed audio to that named bus

#### Scenario: Non-stereo named bus binds and renders through the same discovery path
- **WHEN** a patch declares a valid non-stereo root audio bus (such as 1-channel or 6-channel) matching the host declaration
- **THEN** capability discovery, preparation, and rendering SHALL handle its declared channel count without stereo assumptions

#### Scenario: Unsupported capabilities are disabled and explained truthfully
- **WHEN** the connected adapter declares a module type, routing target, or editing feature unsupported
- **THEN** Trigger SHALL disable or explain the control using capability metadata and SHALL NOT publish a simulated edit

### Requirement: Parameter metadata governs presentation, timing, and host slot stability

Every public parameter exposed by the projection SHALL provide unified metadata: stable `id`, immutable `host_slot`, display `name`, `value_type` (with `enum_values` when enumerated), `unit`, `domain`/`scaling`, `min`/`max`/`default`/`step`, `edit_scope`, `eligibility` (`automation`, `modulation`, `preset`), and `update_timing` (`live`, `next_event`, or `preparation`). Curated controls SHALL bind through this metadata rather than parsing identifier strings. Parameters whose DSP effect latches only on new events (such as `start_offset`) SHALL declare `next_event` timing so controls do not imply unsupported mid-voice seeks. Adding, removing, or reordering structural modules or parameters SHALL NOT renumber existing `host_slot` assignments. Newly added public parameters beyond the 23 established `dandrum.trigger.advanced-drums.v1` compatibility slots SHALL receive monotonic persisted `host_slot` values (`>= 0x6000`), and dynamic DAW parameter-count rescan SHALL remain capability-flagged so hosts requiring fixed slot banks preserve fixed-slot safety.

#### Scenario: Controls bind through metadata and expose truthful update timing
- **WHEN** Trigger binds curated controls for parameters with `live`, `next_event`, and `preparation` update timings and distinct units/domains
- **THEN** each control SHALL derive its formatting, parsing, range, step, scope, and timing cue from parameter metadata without string-splitting parameter IDs, and `next_event` parameters such as `start_offset` SHALL NOT claim live mid-voice seeking

#### Scenario: Host parameter slots remain stable across structural edits
- **WHEN** a structural edit adds or removes an unrelated module or parameter or renames an existing parameter
- **THEN** every surviving public parameter SHALL keep its prior `host_slot` assignment across the update and across save/reopen

### Requirement: Structural patches remain separate from presets and recover safely from failures

Structural graph definitions SHALL remain separate from compatible preset values and sample asset bindings: applying a compatible preset SHALL update only declared `preset_surface` value defaults and resource static arguments without altering modules, cables, `poly` regions, or `host_slot` identities. Structural edits and undo/redo SHALL prepare off the audio thread and publish atomically; preparation or validation failure SHALL preserve the prior accepted patch, signed output, identities, and undo/redo history. Saving and reloading a projected patch SHALL round-trip canonical identities, template provenance, and `host_slot` assignments.

#### Scenario: Failed structural edit preserves accepted patch and audio
- **WHEN** a structural graph or routing edit fails validation or native preparation
- **THEN** the accepted patch, canonical identities, signed audio output, and undo/redo availability SHALL remain unchanged and an actionable diagnostic SHALL be reported

#### Scenario: Patch structure and compatible preset values round-trip cleanly
- **WHEN** a projected patch with canonical identities and a compatible preset are saved, reloaded, and applied in a fresh session
- **THEN** canonical identities, template provenance, and `host_slot` assignments SHALL round-trip identically and the preset SHALL update only declared `preset_surface` targets without altering graph structure
