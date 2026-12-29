## Purpose

Specify how modulation signals are scoped, combined, ranged, timed and routed to destinations.

## Requirements

### Requirement: Modulator scope follows the poly boundary

A modulator's instance scope SHALL be determined only by its placement relative to `poly` regions.
A modulator instantiated inside a `poly` region SHALL have one independent instance per voice. A
modulator instantiated outside every `poly` region SHALL have exactly one instance shared by every
voice that reads it. The engine SHALL NOT provide a separate scope attribute.

#### Scenario: Two held notes keep independent envelopes while sharing one LFO

- **WHEN** a patch places an `adsr` inside a `poly` region and an `lfo` outside it, routes both to
  each voice's level, and two notes are started at different times and held
- **THEN** each voice's rendered level SHALL follow its own envelope from its own note start
- **AND** both voices SHALL read the same LFO value at every sample

#### Scenario: A stolen voice starts its modulators from reset state

- **WHEN** a voice whose in-region `adsr`, `slew` and `lfo` have each advanced to a state that
  differs from their reset state is stolen for a new note, and the voice contains no free-running
  audio source
- **THEN** the new note's rendered output SHALL equal the output of the same note played on a
  never-used voice

#### Scenario: A shared modulator runs freely across notes

- **WHEN** an `lfo` outside every `poly` region has run for a known number of samples and a new
  note starts
- **THEN** the LFO value read by the new voice SHALL continue from the LFO's current phase and
  SHALL NOT restart

### Requirement: Control signals multiply through control_multiply

The engine SHALL provide a `control_multiply` primitive with control inputs `base` and `factor`,
each defaulting to `1.0`, and a control output `value` equal to `base × factor` for every sample.
It SHALL hold no state and SHALL accept only control cables.

#### Scenario: Base gain, envelope and velocity multiply to a known level

- **WHEN** a voice chains two `control_multiply` modules so that a base of `0.5` is multiplied by an
  envelope value of `0.8` and a velocity of `100 / 127`, and routes the result to a `gain` module's
  `gain` input over a constant `1.0` audio signal
- **THEN** the rendered sample SHALL equal `0.5 × 0.8 × (100 / 127)` within floating-point tolerance

#### Scenario: An unconnected factor leaves the base unchanged

- **WHEN** only `base` is connected and carries `-0.25`
- **THEN** `value` SHALL equal `-0.25`

#### Scenario: An audio cable into control_multiply is rejected

- **WHEN** a patch connects an audio output to `control_multiply.factor`
- **THEN** preparation SHALL fail with the port type mismatch diagnostic and SHALL NOT render

### Requirement: Pitch offsets convert through semitones_to_ratio

The engine SHALL provide a `semitones_to_ratio` primitive with a control input `semitones`
defaulting to `0.0` and a control output `ratio` equal to `2^(semitones / 12)` for every sample. It
SHALL hold no state. Pitch offsets from several sources SHALL be summed in semitones by an explicit
`control_mixer` before conversion, and the resulting ratio SHALL multiply a base pitch ratio through
`control_multiply`.

#### Scenario: Known semitone values convert to known ratios

- **WHEN** `semitones` carries `12`, `-12`, `7` and `0` in turn
- **THEN** `ratio` SHALL equal `2.0`, `0.5`, `1.498307` and `1.0` respectively, within
  floating-point tolerance

#### Scenario: Base pitch, a semitone offset and bend combine multiplicatively

- **WHEN** a voice sums a fixed offset of `+7` semitones and a bend of `+5` semitones in a
  `control_mixer`, converts the sum with `semitones_to_ratio`, and multiplies the voice's note
  pitch ratio by the result to drive an oscillator
- **THEN** the oscillator SHALL render at exactly twice the frequency it renders at with both
  offsets at zero

### Requirement: Base value and depth are explicit ports on the combining module

A cable into a control input SHALL replace that input's default or override; the engine SHALL NOT
implicitly add or multiply a modulation signal with a destination's base value. A patch that needs
a base value combined with a modulator SHALL express the base as a port of a combining module: the
`base` input of `control_multiply` for multiplicative destinations, or the `offset` input of
`curve_mapper` for additive destinations, with modulation depth and polarity carried by
`curve_mapper`'s `scale` input. With its `amount` input at the default of `1.0`, `curve_mapper`
clamps the sum of its `value` and `bias` inputs to `0.0`–`1.0` before applying the curve, `scale`
and `offset`, so the modulator feeding it SHALL be unipolar; a bipolar result is produced by
`scale` and `offset`, not accepted as input. An `amount` below `1.0` mixes the unclamped `value`
back in and is outside this requirement. `curve_mapper` is the response-curve module; the general
form for modulation depth, including bipolar sources, is the base-plus-depth convention below.

#### Scenario: A modulator outside the unipolar domain is clamped before depth is applied

- **WHEN** a linear `curve_mapper` with `amount` at `1.0` receives a modulator value of `-0.5`, a
  `scale` of `0.4` and an `offset` of `0.3`
- **THEN** its output SHALL equal `0.3`

#### Scenario: A cable replaces the destination default

- **WHEN** a control input with default `0.75` receives a cable carrying `0.25`
- **THEN** the module SHALL read `0.25`

#### Scenario: Additive modulation around a base uses offset and scale

- **WHEN** a `curve_mapper` with a linear curve receives a modulator value of `0.5`, a `scale` of
  `0.4` and an `offset` of `0.3`
- **THEN** its output SHALL equal `0.5`

#### Scenario: Negative scale inverts modulation depth

- **WHEN** the same `curve_mapper` receives a `scale` of `-0.4` with the same modulator value and
  offset
- **THEN** its output SHALL equal `0.1`

#### Scenario: A unipolar LFO becomes bipolar through scale and offset

- **WHEN** an `lfo`, whose output range is `0.0` to `1.0`, feeds a linear `curve_mapper` with
  `scale` `2.0` and `offset` `-1.0`
- **THEN** the mapped output SHALL be `-1.0` when the LFO is at `0.0` and `1.0` when the LFO is at
  `1.0`

### Requirement: Modulation follows the base-plus-depth convention

The documented form for modulating a destination SHALL be the plugin convention
`destination = clamp(base + source × depth)`: the source and depth multiply in `control_multiply`,
the product and the base sum in `control_mixer`, and the destination clamps the sum to its declared
range. Source and depth MAY each be negative; neither `control_multiply` nor `control_mixer` SHALL
clamp. A host-automated public parameter and a macro are both public values: when both affect one
destination they SHALL combine through this form, the parameter as the base and the macro as a
source with a depth, and neither SHALL override the other. Modulation SHALL NOT change the value
of the public parameter that supplies the base.

#### Scenario: A bipolar source with depth moves the destination around its base

- **WHEN** a base of `0.5` and the product of a source of `-0.5` and a depth of `0.4` are summed
  in a `control_mixer`
- **THEN** the destination SHALL read `0.3`

#### Scenario: A macro and an automated parameter combine

- **WHEN** a public parameter supplies a base of `0.5`, a second public value acting as a macro
  is `0.5`, and the macro's depth is `0.4`
- **THEN** the destination SHALL read `0.7`
- **AND** when only the macro changes to `0.0`, the destination SHALL read `0.5`
- **AND** when only the parameter changes to `0.2` with the macro at `0.5`, the destination SHALL
  read `0.4`

#### Scenario: The modulated sum is clamped at the destination

- **WHEN** a base of `0.9` plus a source of `1.0` times a depth of `0.4` drives a control input
  that declares a range of `0.0` to `1.0`
- **THEN** the module SHALL read `1.0`

### Requirement: Built-in control inputs declare units and clamp to their range

Every built-in control input that declares a minimum or maximum SHALL also declare a unit drawn
from a fixed vocabulary, and capability discovery SHALL expose it. A finite value delivered to a
ranged input by a cable, a default or an override SHALL be clamped to the declared range before
the module reads it, during rendering, without allocation. A control input that declares no range
SHALL NOT be clamped. Unit compatibility between a source and a destination SHALL NOT be checked.

#### Scenario: Every ranged built-in control input has a unit

- **WHEN** the built-in definitions are enumerated
- **THEN** every control input that declares a minimum or maximum SHALL declare a unit from the
  fixed vocabulary, with no exception
- **AND** a failure SHALL name the definition and port that lacks one

#### Scenario: A non-finite value reads as the default, not a bound

- **WHEN** `sample_player.level`, which declares `0.0` to `4.0` with a default of `1.0`, receives
  a cable carrying an infinity or NaN
- **THEN** the module SHALL read the default `1.0` and not a bound of the range, so the sample
  SHALL play at its recorded level

#### Scenario: A cable value above the declared maximum is clamped

- **WHEN** a `gain` module whose `gain` input declares a range of `-4.0` to `4.0` receives a cable
  carrying `9.0` over a constant `0.5` audio signal
- **THEN** the rendered sample SHALL equal `2.0`

#### Scenario: A cable value below the declared minimum is clamped

- **WHEN** the same `gain` input receives a cable carrying `-9.0`
- **THEN** the rendered sample SHALL equal `-2.0`

#### Scenario: Negative gain inverts polarity

- **WHEN** the same `gain` input receives a cable carrying `-1.0`
- **THEN** the rendered sample SHALL equal `-0.5`

#### Scenario: An unranged control input passes values through

- **WHEN** `control_multiply.base`, which declares no range, receives `-250.0`
- **THEN** the module SHALL read `-250.0`

#### Scenario: Clamping does not allocate during rendering

- **WHEN** a prepared instrument with out-of-range cables into ranged control inputs renders blocks
  of the prepared size
- **THEN** the render SHALL perform zero allocations

### Requirement: A non-finite control value reads as the declared default

A non-finite value (NaN or an infinity) delivered to a ranged built-in control input SHALL be
replaced by that input's declared default before the module reads it, during rendering, without
allocation, so that no value outside the declared range reaches a module.

#### Scenario: A non-finite gain reads as unity

- **WHEN** a `gain` module whose `gain` input defaults to `1.0` receives positive infinity,
  negative infinity or NaN over a constant `0.5` audio signal
- **THEN** the rendered sample SHALL equal `0.5`

### Requirement: Update timing is declared per control input and derived for parameters

Every built-in control input SHALL declare its update timing as `live`, `next_event` or
`preparation`, defaulting to `live`. A control input whose value a module latches when a note or
trigger starts SHALL declare `next_event`. A public parameter that maps to a control input and
declares no timing SHALL take that input's timing. A public parameter that declares a timing more
immediate than the input it maps to SHALL be rejected when the document is loaded. Parameter names
SHALL NOT influence derived timing. A parameter that maps to several inputs SHALL take the least
immediate of their timings. Derivation follows parameter mappings through defined modules and
`poly` regions only: a parameter mapped into a packaged library module instance, and a parameter
whose value reaches a latched input through a cable and intervening modules, SHALL derive `live`
when they declare no timing.

#### Scenario: A latched sampler control reports next_event

- **WHEN** capability discovery inspects a patch whose public parameters map to the
  `start_offset`, `variation` and `slice_index` inputs of the sample-playback built-ins that
  declare them, without declaring a timing
- **THEN** each of those parameters SHALL report `next_event`

#### Scenario: A live control reports live regardless of its name

- **WHEN** a public parameter named `start_offset` maps to a `gain` module's `gain` input
- **THEN** it SHALL report `live`

#### Scenario: A parameter may not claim a more immediate timing than its port

- **WHEN** a public parameter maps to a `next_event` input and declares `update_timing: live`
- **THEN** loading the document SHALL fail with a diagnostic naming the parameter, its declared
  timing and the port's timing

#### Scenario: A latched control does not alter a sounding voice

- **WHEN** a note is sounding and the value at a `next_event` input changes mid-note
- **THEN** the sounding voice's rendered output SHALL equal its output without the change
- **AND** the next note SHALL render with the new value

#### Scenario: A live control alters a sounding voice within the block

- **WHEN** a note is sounding and the value at a `live` level input changes at a block boundary
- **THEN** the samples of that block SHALL render with the new value

### Requirement: Velocity is an unrouted linear source

The per-voice velocity intrinsic SHALL carry `velocity / 127` for the activating note, linearly and
without a response curve, for as long as the voice is active. Velocity SHALL NOT scale any signal
unless a cable routes it. A velocity response curve SHALL be expressed by a module between the
intrinsic and its destination.

#### Scenario: Unrouted velocity does not change level

- **WHEN** the same note is played at velocities `32` and `127` through a voice that does not
  connect the velocity intrinsic
- **THEN** the two renders SHALL be sample-for-sample identical

#### Scenario: Routed velocity scales level linearly

- **WHEN** a voice routes the velocity intrinsic to a `gain` module's `gain` input over a constant
  `1.0` audio signal and a note is played at velocity `100`
- **THEN** the rendered sample SHALL equal `100 / 127` within floating-point tolerance

#### Scenario: A response curve is an explicit module

- **WHEN** the velocity intrinsic passes through a `curve_mapper` with the exponential curve before
  reaching the `gain` input and a note is played at velocity `64`
- **THEN** the rendered sample SHALL equal `(64 / 127)²` within floating-point tolerance

#### Scenario: Velocity holds through the release

- **WHEN** a routed-velocity voice receives note-off and continues rendering its release
- **THEN** the velocity intrinsic SHALL keep the activating note's value until the voice is freed
