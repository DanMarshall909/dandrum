## Context

Issue #8 asks for a modulation contract. A read-only audit of the engine on 25 December 2026 found
that more exists than the issue implies, and where the gaps are:

- **Scope** already follows the `poly` boundary and is specified and tested for a per-voice `decay`
  against a shared source (`trigger-kernel-projection`). A new voice resets its in-region `adsr`,
  `slew` and `lfo`; that reset is implemented but not specified.
- **Combination**: only `audio_mixer` and `control_mixer` sum. `multiply` takes and returns audio,
  so its output cannot feed a control input. `curve_mapper` computes `mapped × scale + offset` with
  connectable `scale` and `offset`, which gives additive base and depth but is not specified as
  such. Nothing converts semitones to a ratio, so pitch plus offset plus bend cannot be expressed.
- **Base value**: a cable replaces the destination's default (`graph_processor/render_plan.rs`).
- **Units and ranges**: `ControlDefault` carries `min`, `max` and `unit` (`kernel.rs`), but no
  built-in declares a unit and cable values are not range-checked; each DSP function clamps in its
  own way or not at all.
- **Timing**: `ParameterUpdateTiming` (`kernel/capability.rs`) exists only on public parameters and
  is derived from the parameter or port *name* (`kernel/document.rs`): only names ending in
  `start_offset` become `next_event`. `variation` and `slice_index` are latched in the DSP but
  report `live`.
- **Velocity**: the sample-map player has no hidden velocity gain; velocity only selects zones.

The owner accepted six decisions on 25 December 2026. They are recorded below as decisions 1–6.

Constraints: the engine core stays independent of every front end; rendering stays allocation-free;
new primitives follow the per-kind layout introduced by #56 (`graph_processor/modules/<kind>.rs`
registered in `module_runtime.rs`); DSP tests assert known signed values.

## Goals / Non-Goals

**Goals:**

- A specified, tested contract for modulator scope, combination, base and depth, units and ranges,
  update timing and velocity, expressed entirely through existing typed ports and cables.
- Pitch offset and bend expressible in a patch.
- Truthful update-timing metadata that hosts can rely on.

**Non-Goals:**

- An engine read-out of effective (post-modulation) values, and any Trigger UI for base versus
  effective display.
- Typed unit domains with preparation-time compatibility checks. A Hz-into-ratio mismatch is still
  accepted after this change.
- Voice completion, release and choke semantics (owned by #9).
- Fixing the ADSR time-unit ambiguity and the `note_to_control` note-off behaviour recorded in #62.
- A dedicated route or modulation-matrix primitive.

## Decisions

### 1. Scope is placement relative to `poly`, and nothing else

A modulator inside a `poly` region is per-voice; outside every region it is shared. Considered: a
`scope` attribute on each modulator, or a UI label compiled to placement. Rejected because
placement already produces the behaviour, is already validated by the kernel (poly escape rules),
and a second mechanism could contradict it.

What this change adds is the reset rule: executors inside a region receive `reset_voice` when a
voice is allocated or stolen; executors outside never do. The spec states the observable result
(a stolen voice renders like a fresh one; a shared LFO does not restart). Audio sources are out of
scope: the oscillator deliberately keeps its phase across voice reuse and that is not changed here.

### 2. Two small primitives, not a route primitive

- `control_multiply`: inputs `base` and `factor` (both default `1.0`, unranged), output `value`.
- `semitones_to_ratio`: input `semitones` (default `0.0`, range `-128.0` to `128.0`, unit
  `semitones`), output `ratio`.

Considered: composing from `curve_mapper` alone (works for gain, obscure, cannot do pitch), or a
route primitive with source, destination, amount and polarity (duplicates what cables and
`curve_mapper` already express, and would need its own scope rules).

Both primitives are stateless. `AGENTS.md` lists "needs realtime-safe internal state" among the
conditions for a new built-in; the owner approved these two anyway, on the same footing as the
existing stateless `multiply` and `gain`: they run per sample, are reused by every instrument, and
cannot be expressed as YAML composition at all.

`control_multiply` is binary. A three-way product chains two modules; an N-ary summing-style input
was rejected because a summing port's identity element is `0`, which is wrong for a product.

### 3. The base value is a port on the combiner

A cable keeps replacing the destination's default. Combination is explicit:

```
multiplicative (gain, level):     base ──► control_multiply.base
                                  mod  ──► control_multiply.factor ──► destination

additive (cutoff, position):      mod   ──► curve_mapper.value
                                  depth ──► curve_mapper.scale     (negative inverts)
                                  base  ──► curve_mapper.offset    ──► destination

pitch:   offsets ──► control_mixer ──► semitones_to_ratio ──► control_multiply.factor
         note pitch ratio ───────────────────────────────────► control_multiply.base ──► pitch
```

Evaluation order is therefore the graph's order: resolve the base (default, then override, then
whatever drives the base port), combine, then clamp at the destination (decision 4).

Considered: a hidden modulation input on every destination, or a combiner the compiler inserts.
Both hide structure the user cannot inspect and make "what is the base?" a property of the
destination's type instead of the patch.

### 3a. The documented form is the plugin convention: base + source × depth, clamped

Owner principle (2026-12-25): the engine behaves as a plugin developer would expect unless there
is an excellent reason not to. The convention shared by VST3, AU, CLAP and mainstream synth
modulation matrices is `destination = clamp(base + source × depth)`, where host automation sets
the base, a macro is one more source with a depth, and modulation never writes back to the
parameter. That is expressed with primitives that already exist:

```
source ──► control_multiply.base
depth  ──► control_multiply.factor ──► control_mixer ──► destination (clamps to its range)
base   ────────────────────────────► control_mixer
```

`control_mixer` sums without clamping and `control_multiply` multiplies without clamping, so
bipolar sources and negative depths work. No `control_add` primitive is added: `control_mixer`
already is one, and a duplicate would fail the project's rule for new primitives.

**Macro versus host automation (decided):** they combine. Both are public values; a parameter
supplies the base and a macro is a source with a per-destination depth. Neither overrides the
other, and the engine never chooses a winner, because a destination has one driver and the
combination is in the graph. The takeover model (a mapped macro disables the target's own control)
was rejected as the less expected behaviour for a synth plugin.

`curve_mapper` remains the response-curve module (velocity curves, shaping a 0..1 source), not the
general depth stage.

**`gain.gain` range:** widened from `0.0..4.0` to `-4.0..4.0`. Negative gain is ordinary polarity
inversion in a modular graph and an existing fixture relies on it. A host-facing gain parameter
can still declare a non-negative range of its own.

### 4. Units are declared; ranged inputs clamp at the destination

- Unit vocabulary, as constants on the owning kernel type: `hz`, `ms`, `s`, `db`, `ratio`,
  `semitones`, `normalised`, `gain`, `samples`.
- Every built-in control input with a `min` or `max` declares one. A guard test enumerates the
  built-in registry and names any ranged port without a unit.
- Clamping is applied once, where a control input's buffer is finalised for a step (after cables
  are routed and defaults filled), using the range captured in the render plan at preparation. It
  is one pass over the block with no allocation and no per-kind dispatch. Non-finite values are
  left alone, because modules such as `sample_slicer` read NaN and the infinities as "use the
  default". `spectral_processor.threshold` is skipped by a named list until #62 corrects its
  declared range.
- Inputs with no declared range are not clamped by this rule, so `control_multiply` chains can
  carry any value between themselves. `curve_mapper` is different: its own DSP clamps
  `value + bias` to `0.0`–`1.0` before the curve, `scale` and `offset` (at the default `amount`
  of `1.0`; a lower `amount` mixes the unclamped `value` back in), so it accepts only a unipolar
  modulator. That is existing behaviour and stays; depth on a bipolar signal uses the
  base-plus-depth form in decision 3a instead.

Considered: typed domains checked at preparation (the stronger fix, deferred: it needs a unit
algebra and a migration for every patch), or leaving clamps to each DSP function (the current
state, which is why ranges are untrustworthy).

Existing per-function clamps stay in place in this change; removing the redundant ones is a
follow-up once the uniform clamp has been proven equivalent.

### 5. Timing is a property of the port

`Port` gains an update timing for control inputs, defaulting to `live`. Built-ins that latch a
value at note or trigger start declare `next_event` on that input: `start_offset`, `variation`,
`slice_index`, and any other input the inventory task finds by reading where each DSP function
samples its controls. Public-parameter timing is derived from the mapped port; the name heuristic
in `kernel/document.rs` is deleted.

An explicit alias timing is still allowed, but only if it is no more immediate than the port's
(`live` < `next_event` < `preparation`). A more immediate claim is a load error, because it would
advertise a capability the engine does not have.

Considered: keeping name heuristics (already wrong twice), or making patch authors declare timing
per alias (pushes engine knowledge onto every patch).

### 6. Velocity is raw and linear

The voice intrinsic carries `velocity / 127` while the voice is active. This is the current
behaviour; the change specifies and tests it, including that unrouted velocity leaves level
untouched and that a curve is an ordinary `curve_mapper`.

Considered: a built-in response curve on the intrinsic. Rejected because it hides a transform in a
source and makes two patches with the same cables sound different.

## Risks / Trade-offs

- **Clamping changes the sound of a patch that drives a ranged input out of range today.** →
  Before the clamp lands, render every checked-in patch and example and store signed reference
  hashes; after it lands, any difference is listed in the change and resolved per case (fix the
  patch, or widen the declared range if the wider value was legitimate).
- **Declared ranges may be wrong.** ADSR metadata allows attack 500 ms where the DSP caps at
  100 ms. → The inventory task compares each declared range with the function's own clamp and
  records disagreements; ADSR units and ranges stay undeclared until #62 resolves them.
- **Two sampler parameters change from `live` to `next_event`.** A host that showed them as live
  was already wrong. → Called out in the proposal as visible metadata change; `trigger-host` reads
  the field and needs no code change.
- **Alias timing rejection could break an existing document.** → The inventory task greps every
  checked-in document for explicit `update_timing` before the rule lands.
- **Per-block clamp cost on every ranged control input.** → One pass over a block-sized buffer per
  ranged input, so the cost is proportional to ranged channels × frames. Not measured in this
  change; a timing comparison is a follow-up if profiling shows it matters.
- **`semitones_to_ratio` computes `powf` per sample.** → Acceptable for control-rate use; if
  profiling shows it matters, hold the last input and output and recompute only on change (a
  private optimisation with identical output).

## Migration Plan

1. Land the two primitives and their specs first; they change no existing behaviour.
2. Land port units and the guard test; metadata only.
3. Land port timing and derived alias timing, with the document inventory done first.
4. Land destination clamping last, behind the before/after render comparison.

Each step is a separate commit and can be reverted independently. No stored patch format changes.

## Open Questions

- **ADSR time units (#62):** milliseconds only, or keep the dual interpretation? Until decided,
  ADSR time inputs carry no unit and are exempt from the guard test by an explicit, named list.
- **`note_to_control` zeroing velocity on note-off (#62):** outside a `poly` region this differs
  from the voice intrinsic. Left unchanged and unspecified by this change.
