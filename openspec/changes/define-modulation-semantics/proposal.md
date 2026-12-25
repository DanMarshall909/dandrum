## Why

Modulation in the engine works today by convention, not by contract: nothing specifies when a
modulator is per-voice or shared, how a base value combines with a modulator, what unit or range a
control port expects, or which controls take effect live. Issue #8 asks for that contract so that an
amplitude envelope, a pitch offset and a filter sweep stop inheriting one ambiguous rule, and #9
(replaceable amplitude envelopes) cannot start until it exists.

This change is the engine-only first slice of #8. The owner accepted its six design decisions on
25 December 2026.

## What Changes

- Specify modulator scope: a modulator inside a `poly` region is per-voice and starts from reset
  state with each new voice; a modulator outside every `poly` region is shared and runs freely
  across notes. No new scope attribute is added.
- Add a `control_multiply` primitive (control-rate `base` × `factor`) so that gain-style
  destinations combine multiplicatively through ordinary cables.
- Add a `semitones_to_ratio` primitive (`2^(semitones / 12)`) so that pitch offsets and bend, summed
  in semitones, convert to a ratio that multiplies a base pitch ratio.
- Specify base-plus-modulation as explicit graph structure: the base value is a port on the
  combining module (`control_multiply.base`, `curve_mapper.offset`), never an implicit property of
  the destination. A cable into a destination continues to replace that destination's default.
- Declare a unit on every built-in control input that declares a range, and clamp cable-delivered
  values to the declared range at the destination before the module reads them. **BREAKING** for
  any patch that currently drives a ranged control input outside its declared range.
- Declare update timing (`live`, `next_event`, `preparation`) on built-in control inputs and derive
  a public parameter's timing from the port it maps to, replacing the name-based heuristic. This
  corrects `variation` and `slice_index`, which are latched at note-on but reported as `live`.
  **BREAKING** for a patch whose alias declares a timing more immediate than its target port: it is
  now rejected.
- Specify velocity as a raw linear source (`velocity / 127`) that has no effect on level unless a
  cable routes it; any response curve is an ordinary module in the graph.

- Specify the plugin convention `destination = clamp(base + source × depth)` as the documented
  modulation form, built from `control_multiply` and `control_mixer`, and decide macro versus
  host-automation precedence: they combine, the parameter as base and the macro as a source with
  depth.
- Widen `gain.gain`'s declared range to `-4.0..4.0` so that polarity inversion stays legal once
  clamping applies.

Not in this change: an engine read-out of
effective modulated values, typed unit domains with preparation-time compatibility checks, Trigger
UI presentation of base and effective values, and voice completion semantics (owned by #9).

## Capabilities

### New Capabilities

- `modulation-semantics`: modulator scope and reset, the combining primitives, explicit base and
  depth, per-port units and destination clamping, per-port update timing, and unrouted linear
  velocity.

### Modified Capabilities

None. Existing requirements in `poly-combinator`, `vca-control-routing`, `control-primitives`,
`graph-kernel` and `capability-discovery` keep their current text; the new capability adds
requirements beside them.

## Impact

- **Engine (`src/rust-engine`)**: two new built-ins following the per-kind layout from #56
  (`builtins/module_types.rs`, `builtins/module_kind.rs`, `kernel/builtins.rs`,
  `graph_processor/modules/`, `module_runtime.rs`); port metadata in `kernel.rs`
  (`ControlDefault` unit, new port update timing); alias timing derivation in
  `kernel/document.rs`; destination clamping where cables are routed into control inputs
  (`graph_processor/render_plan.rs` and the arena routing it prepares).
- **Patches and examples**: every checked-in patch and example is rendered before and after
  clamping lands; any that changes is listed and either corrected or its port range widened.
- **Hosts**: `trigger-host` and the adapters read `update_timing` from discovery and need no code
  change, but two sampler parameters change from `live` to `next_event`.
- **Specs and tracking**: new scenarios map to tests in `spec-tests.map`. Issue #62 records that
  ADSR time inputs are ambiguous between milliseconds and a normalised amount; this change does not
  declare units for those ports until that is resolved.
- **Dependencies**: none added.
