## ADDED Requirements

### Requirement: A Moog filter takes a list of adjustments

A `filter` SHALL accept a static `adjustments` list of up to eight entries. Each entry SHALL state its `name`, its `type` and its own settings, and `saturate`, `low_cut` and `high_cut` SHALL state the place they act with `at`. Entries at one place SHALL act in the order listed. A filter without entries SHALL render exactly as one without the list. A list that cannot work SHALL be refused with the reason, and SHALL NOT be ignored.

#### Scenario: Every type reads its own settings

- **WHEN** a list holds a `saturate`, a `low_cut`, a `high_cut` and a `bass_compensation`, with and without their optional settings
- **THEN** each SHALL take the settings it states and neutral defaults for the rest

#### Scenario: An empty list changes nothing

- **WHEN** a Moog filter has an empty `adjustments` list
- **THEN** its render SHALL equal the one of a filter without the list

#### Scenario: A wrong entry is named

- **WHEN** an entry has an unknown type, place or setting, lacks its place, or has a name or a number that is not allowed
- **THEN** loading SHALL fail with a message that gives the position of the entry and what is wrong

#### Scenario: A list that cannot work is refused

- **WHEN** the filter is a biquad, an input would take a name the filter already uses, or a list has two `bass_compensation` entries
- **THEN** the patch SHALL be refused with the reason

### Requirement: Each adjustment adds control inputs

Each adjustment SHALL add a Control input with its own name. The input SHALL carry the `amount` from 0 to 1 of a `saturate` or `bass_compensation`, or the `frequency` from 20 to 20000 Hz of a cut. A `saturate` SHALL also add `<name>_bias`, from -1 to 1. The value stated in the list SHALL be the default. The inputs SHALL behave as any other: they are clamped to their range, read a non-finite value as the default, and take effect on the frame they move.

#### Scenario: A cable moves an adjustment by name

- **WHEN** a cable carries a value, a value beyond the range or NaN into the input of an adjustment
- **THEN** the render SHALL equal the one of a filter whose list states that value, the nearest end, or the default

#### Scenario: An adjustment moves within a block

- **WHEN** the input of an adjustment steps in the middle of a block
- **THEN** the sound SHALL change from that frame and not before

#### Scenario: A command-line override reaches an adjustment

- **WHEN** a render overrides the input of an adjustment by module and name
- **THEN** the filter SHALL take the value, and SHALL refuse one outside the range

### Requirement: Saturation bends the sound at a chosen place

A `saturate` SHALL bend the sound along its `shape`: `smooth`, `hard` or `diode`. It SHALL act at the `input`, the `output`, the `feedback`, or the input of each of the four `stages`. An `amount` of 0 SHALL leave the sound alone. At the input and the output a full-scale sound SHALL keep its level. In the feedback and the stages a quiet signal SHALL pass at its level, or lower with `bias`. `bias` SHALL move the middle of the shape, and silence SHALL stay silent.

#### Scenario: Saturation bends along its shape

- **WHEN** a constant passes a filter that saturates its input or output with each shape, with and without `bias`
- **THEN** the output SHALL settle at the level the shape gives

#### Scenario: Saturation in the loop tames only loud resonance

- **WHEN** a quiet and a full-scale sine pass a filter that saturates its feedback or its stages without `bias`
- **THEN** the quiet one SHALL keep its level to within 0.1 %, and the loud one SHALL NOT

#### Scenario: Neutral adjustments leave the filter as it is

- **WHEN** a filter has a `saturate` at every place and a `bass_compensation`, all with an `amount` of 0
- **THEN** its output SHALL stay within 0.00001 of the plain filter's

### Requirement: Cuts act at a chosen place

A `low_cut` or `high_cut` SHALL be a one-pole filter, 3 dB down at its `frequency`, at the `input`, the `feedback` or the `output`. In the feedback it SHALL set which frequencies resonance acts on. There it also moves the note and the `resonance` at which the filter starts to oscillate.

#### Scenario: Cuts have their exact response

- **WHEN** a quiet sound passes a Moog filter with a low or high cut at any of its places
- **THEN** its level SHALL be within 0.05 dB of the response of the filter and the cut together

#### Scenario: A cut in the feedback moves the oscillation

- **WHEN** a filter at 1 kHz has a `high_cut` of 1 kHz in its feedback
- **THEN** it SHALL sustain 727 Hz at a `resonance` of 0.75, and nothing at 0.65

### Requirement: Bass compensation gives back what resonance takes

A `bass_compensation` SHALL give back the share `amount` of the low-frequency level that resonance takes. It SHALL NOT make up for the rise in level at the cutoff.

#### Scenario: Compensation returns its share of the bass

- **WHEN** a quiet constant passes a Moog filter with `resonance` at 0.9 and an `amount` of 0, 0.5 or 1
- **THEN** its level SHALL settle at -13.6, -4.4 or 0 dB

### Requirement: Adjustments inside the loop are solved within the sample

A Moog filter SHALL solve its feedback within each sample through every adjustment in the loop. It SHALL stay bounded while any of its inputs move, SHALL NOT allocate while it renders, and SHALL start each new voice empty.

#### Scenario: The loop is solved as one

- **WHEN** a filter saturates its stages and its feedback, cuts the lows of its feedback, and receives a saw of up to four times full scale, at 48 kHz, and with its cutoff at its limit at 22.05 and 32 kHz
- **THEN** its output SHALL stay within 0.001 of the exact solution

#### Scenario: A hot sound is solved in few steps

- **WHEN** a saw at four times full scale passes a filter at 2 kHz with `resonance` at 0.9 that saturates its feedback or its stages, with each shape, with and without `bias`
- **THEN** no sample SHALL need more than 14 steps of the solver

#### Scenario: Bias in the stages lowers a quiet sound

- **WHEN** a quiet constant passes a filter without resonance whose stages saturate smoothly at an `amount` of 0.5 and a `bias` of 0, 0.1 or 0.3
- **THEN** its level SHALL settle at 0, -3.3 or -27 dB

#### Scenario: Bias in the feedback weakens resonance

- **WHEN** a quiet constant passes a filter with `resonance` at 0.9 whose feedback saturates smoothly at an `amount` of 0.5 and a `bias` of 0, 0.3 or 1
- **THEN** its level SHALL settle at -13.6, -8.8 or -0.2 dB

#### Scenario: An adjusted filter stays bounded

- **WHEN** every control input jumps to a random value with every sample of noise four times full scale, at 48 kHz
- **THEN** the output SHALL stay below 8, and SHALL be silent after a reset

#### Scenario: A stolen voice starts empty

- **WHEN** a `poly` steals a voice whose filter has adjustments
- **THEN** the new note SHALL render as the first note did
