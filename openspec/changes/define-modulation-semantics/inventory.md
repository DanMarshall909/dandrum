# Control input inventory (tasks 1.1 and 1.2)

Taken from the source at `da878398`, before this change adds anything, by reading
`kernel/builtins.rs` and the production (kernel path) DSP. Nothing here was measured by rendering.
It is input for the unit, clamping and timing tasks.

The two primitives this change adds are not in the table: `control_multiply.base` and `.factor`
declare no range, and `semitones_to_ratio.semitones` declares -128 to 128 and has no DSP clamp.

## 1.1 Built-in control inputs

How to read the table:

- "Sampled" is when the DSP reads the input buffer. Defaults and host parameter values are written
  into the buffer once per rendered segment, so a host change takes effect at the next segment.
- "per sample" means read on every frame. "note-on" means latched when a note or trigger starts.
- "-" means none declared. An input with no default reads 0 when nothing is cabled.
- **DISAGREES** marks a declared range that the DSP does not honour as written.

| Definition.port | Default | Declared range | Clamp the DSP applies | Sampled |
|---|---|---|---|---|
| `oscillator.pitch` | 1.0 | 0..64 | none. **DISAGREES** (unclamped) | per sample |
| `gain.gain` | 1.0 | 0..4 | none. **DISAGREES** (unclamped) | per sample |
| `control_mixer.inputs` | - | - | none | per sample |
| `adsr.attack` | 5 | 0..500 | value > 1: clamp to 2..100 ms; otherwise lerp(2, 100, value). **DISAGREES** (#62) | per sample |
| `adsr.decay` | 30 | 1..5000 | value > 1: clamp to 10..1000 ms; otherwise lerp(10, 1000, value). **DISAGREES** (#62) | per sample |
| `adsr.sustain` | 0.7 | 0..1 | 0..1 | per sample |
| `adsr.release` | 200 | 0..10000 | value > 1: clamp to 10..3000 ms; otherwise lerp(10, 3000, value). **DISAGREES** (#62) | per sample |
| `slew.value` | - | - | none | per sample |
| `slew.glide` | 0 | - | switch at > 0.5 | per sample |
| `slew.time_ms` | 60 | 0..5000 | at least one sample; no maximum. **DISAGREES** | per sample |
| `lfo.rate` | 1 | - | at least 0 | per sample |
| `filter.cutoff` | 0.5 | - | 20 * 400^value Hz, then the algorithm's own limits; comb clamps value to 0..1 | per sample |
| `filter.resonance` | 0 | - | moog: value * 0.99, clamped 0..0.99; biquad: Q 0.1 + 9.9 * value, clamped 0.1..20; comb: 0..1 | per sample |
| `filter.gain` | 0.5 | - | value * 48 - 24 dB; only the peaking biquad uses it | per sample |
| `sampler.rate` | 1 | - | at least 0 | per sample while playing |
| `sampler.start` | - | - | 0..1 | note-on |
| `sampler.loop_enabled` | - | - | switch at > 0.5 | per sample while playing |
| `sampler.loop_start` | - | - | 0..1 | per sample while looping |
| `sampler.loop_end` | - | - | 0..1 | per sample while looping |
| `sample_player.pitch_ratio` | 1 | 0.125..8 | 0.125..8 (non-finite reads 1) | per sample while playing |
| `sample_player.start_offset` | 0 | 0..1 | 0..1 (non-finite reads 0) | **note-on** |
| `sample_player.level` | 1 | 0..4 | 0..4 (non-finite reads 1) | per sample while playing |
| `sample_player.pan` | 0 | -1..1 | -1..1, then again after adding region pan | per sample |
| `sample_zone_selector.variation` | 0 | 0..1 | undetermined: the definition has no `ModuleKind` and no executor | undetermined |
| `sample_slicer.slice_index` | 0 | - | must be a whole number naming a slice, else the trigger is silent | **note-on** |
| `sample_slicer.pitch_ratio` | 1 | 0.125..8 | 0.125..8 (non-finite reads 1) | per sample while playing |
| `sample_slicer.level` | 1 | 0..4 | none. **DISAGREES** (unclamped) | per sample while playing |
| `sample_map_player.pitch_ratio` | 1 | 0.125..8 | 0.125..8 on the product with the zone's group input | per sample while playing |
| `sample_map_player.start_offset` | 0 | 0..1 | 0..1 on the sum with the group input | **note-on** |
| `sample_map_player.level` | 1 | 0..4 | 0..4 on the product with the group input | per sample while playing |
| `sample_map_player.pan` | 0 | -1..1 | -1..1 on the sum with the group input, then again with zone pan | per sample |
| `sample_map_player.variation` | 0 | 0..1 | 0..1 on the sum with the group input | **note-on** |
| `sample_map_player.group_N_pitch_ratio` | 1 | 0.125..8 | only on the combined product. **DISAGREES** | as global input |
| `sample_map_player.group_N_start_offset` | 0 | 0..1 | only on the combined sum. **DISAGREES** | **note-on** |
| `sample_map_player.group_N_level` | 1 | 0..4 | only on the combined product. **DISAGREES** | as global input |
| `sample_map_player.group_N_pan` | 0 | -1..1 | only on the combined sum. **DISAGREES** | as global input |
| `sample_map_player.group_N_variation` | 0 | 0..1 | only on the combined sum. **DISAGREES** | **note-on** |
| `dynamics_processor.sidechain_in` | - | - | none; exactly 0 means no sidechain | per sample |
| `dynamics_processor.threshold` | 0.3 | - | value clamped 0..1, mapped to -80..0 dB | per sample |
| `dynamics_processor.below_ratio` | 0.05 | - | 0..1 mapped to 0..20 (then at least 0.001) | per sample |
| `dynamics_processor.above_ratio` | 0.077 | - | 0..1 mapped to 1..40 | per sample |
| `dynamics_processor.attack` | 0.05 | - | 0..1 mapped logarithmically to 0.1..100 ms | per sample |
| `dynamics_processor.release` | 0.1 | - | 0..1 mapped logarithmically to 10..3000 ms | per sample |
| `dynamics_processor.knee` | 0 | - | 0..1 mapped to 0..12 dB | per sample |
| `dynamics_processor.makeup_gain` | 0 | - | 0..1 mapped to 0..24 dB | per sample |
| `dynamics_processor.attack_gain` | 0.5 | - | 0..1 mapped to -24..24 dB | per sample |
| `dynamics_processor.sustain_gain` | 0.5 | - | 0..1 mapped to -24..24 dB | per sample |
| `saturator.drive` | - | - | 0..1 mapped to 0..48 dB | per sample |
| `saturator.bias` | - | - | 0..1 mapped to -1..1, so an uncabled input applies a bias of -1 | per sample |
| `saturator.curve_select` | - | - | round(value * 4), clamped 0..4 | per sample |
| `convolution.mix` | 1 | - | 0..1 | per sample |
| `frequency_splitter.crossover_hz` | 0.2 | - | value * 16000 + 40 Hz, clamped 40..20000 (normalised despite the name) | per sample |
| `spectral_processor.threshold` | -40 | -100..0 | reads the value as 0..1: value * 80 - 40 dB, unclamped. **DISAGREES** (the default gives -3240 dB) | per sample |
| `spectral_processor.mix` | 1 | 0..1 | none. **DISAGREES** (unclamped) | per sample |
| `echo.time_left_ms`, `.time_right_ms` | 0.3 | - | 0..1 mapped to 1..2000 ms (normalised despite the name) | per sample |
| `echo.feedback` | 0.5 | - | 0..0.99 | per sample |
| `echo.damping_cutoff` | 0.5 | - | 20 * 1000^value Hz, then the one-pole clamps to 20..Nyquist | per sample |
| `echo.wet`, `.dry` | 0.7, 0.5 | - | 0..1 | per sample |
| `echo.sync_division` | - | - | not read by the kernel DSP | never |
| `echo.ping_pong` | - | - | switch at > 0.5 | per sample |
| `reverb.decay_time` | 0.35 | - | 0..1 mapped to 0.1..10 s | per sample |
| `reverb.room_size` | 0.7 | - | 0..1 | per sample |
| `reverb.pre_delay` | 0 | - | 0..1 mapped to 0..250 ms | per sample |
| `reverb.damping` | 0.3 | - | 20 * 1000^value Hz, clamped 20..20000 | per sample |
| `reverb.diffusion`, `.stereo_width` | 0.5, 0.5 | - | 0..1 | per sample |
| `reverb.wet`, `.dry` | 0.7, 0.5 | - | 0..1 | per sample |
| `envelope_follower.attack`, `.release` | 5, 50 | - | at least 0 ms | per sample |
| `envelope_follower.amount`, `.offset` | 1, 0 | - | none on the input; the output is clamped 0..1 | per sample |
| `envelope_follower.invert` | 0 | - | switch at > 0.5 | per sample |
| `curve_mapper.value` | - | - | none on the input; value + bias is clamped 0..1 before the curve. The raw value is also mixed in, unclamped, when `amount` < 1 | per sample |
| `curve_mapper.amount` | 1 | 0..1 | 0..1 | per sample |
| `curve_mapper.bias` | 0 | -1..1 | none on the input; value + bias is clamped 0..1. **DISAGREES** | per sample |
| `curve_mapper.scale`, `.offset` | 1, 0 | -64..64 | none; the output is clamped to +/-1000000. **DISAGREES** | per sample |
| `decay.time_ms` | 100 | 1..5000 | at least one sample; no maximum. **DISAGREES** | per sample while running |
| `control_to_audio.in` | - | - | none | per sample |
| `control_delay.value` | - | - | retired kind with no renderer | never |
| `feedback_delay.value` | - | - | none | captured per block |

`script` ports are declared by each patch, so the built-in has no control input of its own.

Latched inputs for the timing task: `sampler.start`, `sample_player.start_offset`,
`sample_slicer.slice_index`, and `sample_map_player.start_offset`, `.variation`,
`.group_N_start_offset`, `.group_N_variation`. `sampler.start` is not named in the design.
`sample_zone_selector.variation` also declares `next_event`: nothing executes it, and a selector acts
only on note events, so `live` would be the riskier claim.

Derived timing limits:

- A `$LIB` package instance is resolved at preparation, after parameter metadata is built, so a
  parameter mapped into one reports `live` and no ordering check applies. The shipped packages
  publish no control input that reaches a latched one.
- Timing follows port mappings, not cables. A parameter that reaches a latched input through a cable
  from another module takes the timing of the input it maps to.
- `web/trigger/engine/kernel-projection.mjs` (`inferUpdateTiming`) still derives timing from names
  for the browser preview, which does not read the engine metadata.

## 1.2 Documents the timing and clamping tasks could affect

Scope of the search: tracked `*.yaml`, `*.yml` and `*.json` files outside `third_party/`,
`openspec/` and `docs/migrations/` that have a `modules` list (98 graph documents). Graphs written
inline in Rust or C++ test sources were **not** checked for out-of-range cables: undetermined.

### Explicit `update_timing`

No checked-in patch, example, preset or fixture file declares it. The only declarations are inline
in `src/rust-engine/src/kernel/document/tests.rs`
(`explicit_parameter_metadata_validates_and_preserves_slots_across_edits`): `live` on a parameter
mapped to `gain.gain` and `preparation` on one mapped to `oscillator.pitch`. Neither claims to be
more immediate than its port, so the ordering rule would accept both.

Parameters that would change from `live` to `next_event` under derived timing:

- `examples/patches/advanced-drum-kit.yaml`: `drums.variation` and the per-group variation
  parameters.
- `examples/patches/advanced-break-slicer.yaml`: `break.slice_index`.

### Public values that can leave a port's declared range

| Document | Path | Effect of clamping |
|---|---|---|
| `tests/fixtures/plugin-ui-knob.yaml` | `level` (-1..1) to `gain.gain` (0..4) | **Breaks**: negative levels would render silence. `tests/cpp/PluginLiveProcessorTest.cpp` asserts a signed -0.5 output; four other C++ tests load the fixture (effect on them undetermined). |
| `examples/patches/synthetic-808-kick.yaml` | `decay_ms` (50..2000) to `adsr.decay` | In the declared range; the DSP already caps at 1000 ms (#62). |
| `examples/patches/tb303-acid.yaml` | `filter_decay_ms` (50..3000) to `adsr.decay` | Same. |

Every other public port that maps to a ranged input has bounds inside the port's range.

### Unbounded definition ports that map to ranged inputs

These ports belong to inner definitions and are not exposed at the root, so no host value reaches
them. Only a default or a cable inside the patch feeds the ranged input.

| Document | Path | What feeds it |
|---|---|---|
| `examples/patches/module-hidden-internals.yaml` | `plucked_cell.bend` to `oscillator.pitch` (0..64) | Nothing is cabled; the default, 1, is inside. |
| `examples/patches/module-velocity-vca.yaml` | `velocity_vca.envelope` to `gain.gain` (0..4) | An `adsr` envelope (0..1), inside. |

The frozen legacy copies of these two patches under
`src/rust-engine/tests/fixtures/unify-graph-kernel/legacy/` declare the same two ports.

### Cables into ranged inputs

No checked-in default or override on a ranged input is outside its range. The cable sources found
are envelopes (`adsr`, `decay`, 0..1), `envelope_follower` (0..1), voice and `note_to_control`
velocity (0..1), `env + lfo` through `control_mixer` (0..2 into `gain.gain`), note pitch ratios
into `oscillator.pitch` (at most about 57), `curve_mapper` pitch sweeps (note ratio plus at most
4.7, so under 64), `slew` of a note ratio, and `curve_mapper` to `curve_mapper.offset`. By this
static reading none leaves its destination's range. Task 6.3's before and after renders remain the
proof.

Documents with such cables: the patches under `examples/patches/` (including `drums/`), the two
`drum_machine` and `drum_voice` entries in `src/rust-engine/module-library/1.0.0/`, and the frozen
copies under `src/rust-engine/tests/fixtures/unify-graph-kernel/legacy/`.

## 6.3 Render comparison after clamping

`render_baseline_tests.rs` re-rendered every document in
`src/rust-engine/tests/fixtures/modulation-baseline/render-digests.txt`, recorded at `d8d7c576` plus
the test itself, after destination clamping landed. **No line differs**, so no patch was corrected,
no range was widened for a document and no baseline line was re-recorded. Lowering `gain.gain`'s
maximum to 1.0 as a fault injection changed 16 or more lines, so the comparison does see clamping.

Limits of the comparison: 12288 frames per document at fixed notes; public controls only at their
defaults and at both declared extremes; the 40 frozen `legacy/` documents do not load through the
kernel path and are recorded only by their load diagnostic.
Three documents render silence in every variant (`examples/patches/script-drum-event-router.yaml` and
the standalone `drum_machine` and `drum_voice` library entries), so their hashes prove little. The
hashes are of exact float bits and may be platform-specific.

### Declared ranges that disagreed with the DSP

| Port | Resolution |
|---|---|
| `adsr.decay` | Minimum corrected from 1 to 0: the DSP reads 0..1 as a normalized position, so clamping to 1 turned the shortest decay into the longest. |
| `spectral_processor.threshold` | **Not clamped** (`UNCLAMPED_RANGED_INPUTS`). It declares -100..0 dB with a default of -40, and the DSP reads `value * 80 - 40` dB. Open: decide the port's real range and unit. |

### Behaviour that clamping newly narrows (no checked-in document or test relies on it)

- `curve_mapper.scale` and `.offset` stop at -64..64; the DSP accepted any value and limited only its
  output to +/-1000000. A patch that mapped 0..1 onto milliseconds or hertz this way is now limited.
- `sample_map_player.group_N_start_offset` and `.group_N_variation` stop at 0; a negative group
  value used to act as a relative offset before the combined sum was clamped.
- `oscillator.pitch` 0..64, `slew.time_ms` up to 5000, `decay.time_ms` 1..5000,
  `sample_slicer.level` 0..4, `spectral_processor.mix` 0..1 and `curve_mapper.bias` -1..1 were
  unclamped in the DSP.

Infinite and NaN samples are not clamped: several DSP functions read them as "use the default".
