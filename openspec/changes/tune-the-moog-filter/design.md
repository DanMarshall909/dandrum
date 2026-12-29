## Decisions

- **The list is a static argument.** It is fixed when the patch is prepared, and `static` is where such settings already
  live. The added inputs follow from it, as channel counts do. Only a node's own list counts, not a definition's.
- **Inputs are named by the author.** The names must differ from the filter's own ports.
- **Saturation keeps a different level in the loop.** Outside it a full-scale sound keeps its level. Inside it a quiet
  sound does, and no shape is steeper than 1, so an adjustment cannot make the loop stronger than `resonance` sets it.
  Bias rests on a flatter part of the shape, so less of a quiet signal passes. In the stages that lowers the sound, and at
  the extreme mutes it. In the feedback it weakens the resonance, which brings bass back. Making that level up would make
  loud parts steeper than 1 and add resonance.
- **Nothing in the loop falls as its input rises.** The loop then has one solution, which a guarded Newton search finds.
  Wave folding would break this, so it stays outside the filter, in `saturator`.
- **A cut in the feedback moves the pitch.** It is a property of the circuit and is documented, not corrected.
- **The plain ladder keeps its own code**, so patches without adjustments keep their sound and their cost.

## Limits

- Moog only. A list on a biquad or comb is refused.
- No oversampling. Hard shapes at a high amount alias, most on high notes.
- A `saturate` with a bias leaves a constant offset in a sound. A `low_cut` at the output removes it.

## Later types

The same form has room for `level`, `response` (slopes and filter types from the stages), a `curve` per adjustment, drift,
key tracking, and resonance limiting.
