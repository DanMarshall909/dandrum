## Purpose

Specify the filter module with multiple algorithms (biquad, Moog ladder, diode ladder, comb) and algorithm-adaptive control ports.

## Requirements

### Requirement: Filter module supports multiple algorithms

The system SHALL include a `filter` built-in module type with a configurable `algorithm` parameter (`biquad`, `moog`,
`diode_ladder`, `comb`). The module SHALL expose a single `audio_in` (Audio) input and `audio_out` (Audio) output. Control inputs (
`cutoff`, `resonance`, `gain`) SHALL adapt their semantics to the active algorithm. The `mode` parameter is specific to
the `biquad` algorithm.

#### Scenario: Filter module with biquad algorithm provides LP/HP/PEQ modes

- **WHEN** a filter module is configured with `algorithm: biquad` and `mode: lowpass`
- **THEN** the filter SHALL apply a low-pass biquad filter
- **WHEN** `mode: highpass`
- **THEN** the filter SHALL apply a high-pass biquad filter
- **WHEN** `mode: peaking`
- **THEN** the filter SHALL apply a peaking EQ filter

#### Scenario: Moog ladder algorithm provides 4-pole resonant low-pass

- **WHEN** a filter module is configured with `algorithm: moog`
- **THEN** the filter SHALL apply a 4-pole low-pass ladder filter

#### Scenario: Comb algorithm provides delay-based filtering

- **WHEN** a filter module is configured with `algorithm: comb` and `comb_type: feedback`
- **THEN** the filter SHALL apply a feedback comb filter
- **WHEN** `comb_type: feedforward`
- **THEN** the filter SHALL apply a feedforward comb filter

### Requirement: Biquad low-pass filter passes frequencies below cutoff

The biquad low-pass mode SHALL preserve frequencies below the configured cutoff while attenuating frequencies above it.

#### Scenario: Low-pass attenuates high frequencies

- **WHEN** a biquad filter configured with `mode: lowpass`, `cutoff` at 0.1, `resonance` at 0.0
- **THEN** the magnitude response at 0.1 normalized frequency SHALL be within 3 dB of unity, and at 0.5 normalized
  frequency SHALL be at least 12 dB below the passband

### Requirement: Biquad high-pass filter attenuates low frequencies

The biquad high-pass mode SHALL preserve frequencies above the configured cutoff while attenuating frequencies below it.

#### Scenario: High-pass attenuates low frequencies

- **WHEN** a filter configured with `mode: highpass`, `cutoff` at 0.3, `resonance` at 0.0
- **THEN** the magnitude at 0.5 normalized freq SHALL be within 3 dB of unity, and at 0.05 SHALL be at least 12 dB below
  the passband

### Requirement: Biquad parametric EQ boosts or cuts a frequency band

The biquad peaking mode SHALL boost or cut a band centered on the configured cutoff according to the gain control.

#### Scenario: PEQ boosts at center frequency

- **WHEN** a filter configured with `mode: peaking`, `cutoff` at 0.2, `resonance` at 0.5, `gain` at 0.75 (≈ +12 dB)
- **THEN** the magnitude at 0.2 normalized freq SHALL be at least 6 dB above unity

#### Scenario: PEQ cuts at center frequency

- **WHEN** a filter configured with `mode: peaking`, `cutoff` at 0.2, `resonance` at 0.5, `gain` at 0.25 (≈ −12 dB)
- **THEN** the magnitude at 0.2 normalized freq SHALL be at least 6 dB below unity

#### Scenario: Q controls PEQ bandwidth

- **WHEN** a peaking EQ with +12 dB has `resonance` at 0.3 (wide) vs 0.8 (narrow)
- **THEN** the narrow Q response SHALL have a narrower −3 dB bandwidth

### Requirement: Moog ladder filter produces resonant 4-pole low-pass

The Moog ladder algorithm SHALL be a four-pole low-pass that solves its feedback within each sample. Its level at the
cutoff SHALL depend on `resonance` and not on `cutoff`. From a `resonance` of about 0.95 it SHALL sustain an
oscillation at its cutoff once a sound has started it, at a level its saturation sets. The cutoff SHALL stop at 0.49 of
the sample rate. Low frequencies lose level as `resonance` rises, as in the analogue ladder.

#### Scenario: Moog resonance emphasizes cutoff

- **WHEN** a quiet sound passes a Moog filter with its cutoff at 400 Hz, 2 kHz or 12 kHz
- **THEN** the level at the cutoff SHALL be -12.0, -5.6 or 13.2 dB at a `resonance` of 0, 0.5 or 0.9

#### Scenario: Moog filter has 24 dB/oct rolloff

- **WHEN** a Moog filter with `cutoff` at 0.1 and `resonance` at 0.0 is measured via impulse response
- **THEN** the rolloff above cutoff SHALL be at least 18 dB/octave (4-pole characteristic)

#### Scenario: Moog self-oscillates at high resonance

- **WHEN** an impulse passes a Moog filter with `resonance` at 0.98 or 1 and a cutoff from 200 Hz to 16 kHz, and no
  further input follows
- **THEN** the output SHALL settle to a sustained oscillation within 1 cent of the cutoff

#### Scenario: A silent Moog filter stays silent

- **WHEN** a Moog filter with `resonance` at 1 has received nothing but silence
- **THEN** its output SHALL be silence

#### Scenario: A Moog filter does not ring near the Nyquist frequency

- **WHEN** an impulse passes a Moog filter at 22.05, 44.1, 48 or 96 kHz, at any `cutoff` and a `resonance` up to 0.9
- **THEN** it SHALL NOT leave a sustained oscillation near the Nyquist frequency

#### Scenario: A Moog filter stays bounded while its settings jump

- **WHEN** `cutoff` and `resonance` jump to random values with every sample of an input four times full scale
- **THEN** the output SHALL stay below 8, twice the peak of the input

#### Scenario: A falling Moog cutoff releases no burst

- **WHEN** `cutoff` falls from 1.2 to between 0 and 0.5 in one step at 48 kHz, with silence or a full-scale saw as input
- **THEN** the peak after the step SHALL stay below 1.5 times the louder of the levels before it and after it settles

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

### Requirement: A Moog filter can run at twice the sample rate

A `filter` SHALL accept a static `oversampling` of 1 or 2, with 1 as the default. At 1 the filter SHALL render as without the setting. At 2 a Moog or diode ladder, with its adjustments, SHALL run at twice the sample rate, so that its harmonics fold back less and a high `cutoff` keeps more of its slope. The conversions SHALL keep every level up to 20 kHz at 48 kHz. A setting that cannot work SHALL be refused with the reason.

#### Scenario: Oversampling is off by default

- **WHEN** a Moog filter has an `oversampling` of 1, or none, or 2
- **THEN** the first two SHALL render the same samples, and the third SHALL differ

#### Scenario: The conversions keep audible levels

- **WHEN** a sine at 20 Hz, 1, 10 or 20 kHz passes the conversions at 48 kHz without a filter
- **THEN** its level SHALL stay within 0.001 dB

#### Scenario: Harmonics fold back less

- **WHEN** a 7 kHz sine is clipped hard inside a filter at 48 kHz
- **THEN** the false tone at 13 kHz SHALL be at least 35 dB lower with oversampling than without

#### Scenario: A high cutoff keeps more of its slope

- **WHEN** a quiet 18 kHz sine passes a filter at 12 kHz without resonance, at 48 kHz
- **THEN** it SHALL be 22.3 dB down with oversampling and 33.4 dB without, where an analog filter gives 20.5 dB

#### Scenario: An oversampled tail ends

- **WHEN** a sound stops, or a voice is stolen or reset
- **THEN** the filter SHALL fade to exact silence, and a new voice SHALL start empty

#### Scenario: An oversampling that cannot work is refused

- **WHEN** `oversampling` is neither 1 nor 2, or is 2 with another algorithm
- **THEN** the patch SHALL be refused with the reason

### Requirement: Diode ladder filter follows the TB-303

With `algorithm: diode_ladder` a `filter` SHALL be a low-pass of four stages that load each other, as in the TB-303. It SHALL solve its feedback within each sample, ring at its cutoff, and sustain itself only near full resonance. A low cut of 43 Hz SHALL act on its feedback, and 0.165 of the feedback SHALL be added to its gain, as the original's coupling capacitors and amplifier do. It SHALL accept `oversampling`, and SHALL refuse `adjustments` with the reason.

#### Scenario: The diode ladder steepens gradually

- **WHEN** a quiet sine passes a diode ladder at 1 kHz without resonance, at 48 kHz
- **THEN** it SHALL be 3.0 dB down at 100 Hz, 10.6 dB at 300 Hz, 25.3 dB at 1 kHz and 58.0 dB at 4 kHz, within 0.05 dB

#### Scenario: The diode ladder matches a recorded TB-303 note

- **WHEN** an ideal saw passes a diode ladder tuned to a dark note of a TB-303, and one low cut
- **THEN** the first 12 harmonics SHALL be within 0.2 dB of the recording

#### Scenario: The diode ladder rings at its cutoff

- **WHEN** an impulse passes a diode ladder at 4 kHz or 8 kHz, at 44.1 or 96 kHz
- **THEN** it SHALL sustain a tone within 1.5 % of the cutoff at a `resonance` of 1, and die away at 0.9

#### Scenario: Diode ladder resonance follows the circuit into the bass

- **WHEN** quiet sines from 30 to 950 Hz pass a diode ladder at 1 kHz with `resonance` at 0.25, 0.5 or 0.65
- **THEN** each SHALL be within 0.1 dB of the response of the ladder, its feedback, the low cut and the added gain

#### Scenario: A diode ladder stays bounded

- **WHEN** the input is far too loud, the settings of a diode ladder jump, its cutoff is 0 Hz, or its sound ends
- **THEN** its feedback SHALL still balance, its output SHALL stay below 4, and it SHALL fade to exact silence

#### Scenario: A diode ladder in a patch

- **WHEN** a patch sets `algorithm: diode_ladder`, with or without `oversampling: 2`
- **THEN** it SHALL render without allocation, and a new or stolen voice SHALL start empty

#### Scenario: A diode ladder refuses adjustments

- **WHEN** a diode ladder has a list of `adjustments`
- **THEN** the patch SHALL be refused with the reason

### Requirement: Comb filter produces periodic notches or peaks

The comb algorithm SHALL place its peaks at the whole multiples of its comb frequency, the reciprocal of its delay
time, in both feedforward and feedback modes. A feedforward comb SHALL place its notches midway between those peaks,
and a feedback comb its troughs.

#### Scenario: Feedforward comb produces notches

- **WHEN** a feedforward comb at 48 kHz with a delay of 96 samples (2 ms, a comb frequency of 500 Hz) and gain 0.7 is
  measured by its impulse response
- **THEN** its level SHALL be +4.61 dB at 500 Hz and 1000 Hz, and −10.46 dB at 250 Hz and 750 Hz

#### Scenario: Feedback comb produces peaks

- **WHEN** a feedback comb at 48 kHz with a delay of 96 samples and gain 0.7 is measured by its impulse response
- **THEN** its level SHALL be +10.46 dB at 500 Hz and 1000 Hz, and −4.61 dB at 250 Hz and 750 Hz

### Requirement: Filter has algorithm-adaptive control ports

The filter module SHALL expose `audio_in` (Audio), `cutoff` (Control), `resonance` (Control), and `gain` (Control) input
ports. Port interpretation depends on algorithm. `cutoff` SHALL declare the range 0 to 1.2, where 0 is 20 Hz, 1 is
20 kHz and 1.2 is about 80 kHz.

#### Scenario: Filter ports are registered in the built-in registry

- **WHEN** querying the built-in registry for the `filter` module type
- **THEN** the definition SHALL have input ports `audio_in`, `cutoff`, `resonance`, `gain` and output port `audio_out`

#### Scenario: Modulation drives cutoff beyond its range

- **WHEN** a cable into `cutoff` carries -0.25 or -100, or 1.25 or 100, with any algorithm
- **THEN** the filter SHALL render exactly as it does with `cutoff` at 0, or at 1.2

#### Scenario: Modulation takes cutoff past 20 kHz

- **WHEN** a cable at 768 kHz carries 1.0, 1.1 or 1.2 into the `cutoff` of a feedforward comb
- **THEN** its echo SHALL arrive 38, 19 or 9 frames late, one period of 20, 39.9 or 79.6 kHz

#### Scenario: Cutoff modulation routes through the cutoff port

- **WHEN** an LFO output is connected to a filter's `cutoff` input
- **THEN** graph validation SHALL accept the route as compatible Control-to-Control

### Requirement: Filter algorithms handle edge cases

All filter algorithms SHALL remain numerically stable and isolate state between independent instances.

#### Scenario: No NaN for extreme parameters

- **WHEN** a biquad filter with `cutoff` at 0.0 processes any input
- **THEN** output SHALL not contain NaN values
- **WHEN** a Moog filter with `resonance` at 1.0 processes any input
- **THEN** output SHALL be finite (bounded)
- **WHEN** a comb filter with `gain` at 1.0 processes any input
- **THEN** output SHALL be finite (no unbounded growth)

#### Scenario: Filter state is isolated per voice

- **WHEN** two voice-scoped filter instances process different input signals
- **THEN** their internal state (biquad delay, Moog pole states, comb delay line) SHALL be independent

### Requirement: Comb cutoff sets the comb frequency

The comb algorithm SHALL read `cutoff` through the same control-to-frequency curve as the other filter algorithms and
SHALL set its delay to the sample rate divided by that frequency, in fractional samples and never less than one
sample, so that the comb sounds at that frequency. Raising `cutoff` SHALL raise the pitch of the comb.

#### Scenario: Cutoff control maps to the shared frequency curve

- **WHEN** a comb filter at 48 kHz receives `cutoff` 2/3
- **THEN** its delay SHALL be 24 samples, the period of 2 kHz

#### Scenario: Raising cutoff shortens the delay

- **WHEN** a comb filter at 48 kHz receives `cutoff` 0.0 and then `cutoff` 1.0
- **THEN** its delay SHALL be 2400 samples and then 2.4 samples

#### Scenario: A period between whole samples is kept

- **WHEN** a comb filter at 44 kHz receives `cutoff` 1.0, which is 20 kHz
- **THEN** its delay SHALL be 2.2 samples

#### Scenario: A comb between whole samples plays in tune

- **WHEN** a feedback comb at 44.1 kHz with a delay of 14.7 samples, the period of 3 kHz, and gain 0.99 is measured by
  its impulse response
- **THEN** its level at 3 kHz SHALL be 30.6 dB within 0.5 dB
- **AND** SHALL be more than 10 dB above its level at 2940 Hz, the frequency of a 15-sample delay

### Requirement: Comb delay is exact and survives changes

The comb algorithm SHALL delay by its delay length, exactly for a whole-sample delay. A delay between whole samples
SHALL be read by linear interpolation of the two samples either side of it, so that a feedback comb stays bounded
however fast its delay moves. A delay that is not a number SHALL become the shortest delay. Changing the delay while
audio is held SHALL keep held samples in order, SHALL keep samples the new delay can still reach, and SHALL NOT
allocate.

#### Scenario: An impulse returns after exactly the delay

- **WHEN** a feedback comb with a 4-sample delay and gain 0.5 receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 1.0 at frame 4 and 0.5 at frame 8, and 0.0 on every other frame up to frame 8

#### Scenario: A half-sample delay splits an impulse over two frames

- **WHEN** a feedback comb with a 5.5-sample delay and gain 0.0 receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 0.5 at frame 5 and 0.5 at frame 6, and 0.0 on every other frame

#### Scenario: A quarter-sample delay weighs the nearer frame more

- **WHEN** a feedback comb with a 1.25-sample delay and gain 0.0 receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 0.75 at frame 1 and 0.25 at frame 2, and 0.0 on every other frame

#### Scenario: Feedback between whole samples stays within the whole-sample level

- **WHEN** a feedback comb at gain 0.99 with a delay of 1.5, 1.999, 2.0001, 2.5, 5.25, 5.5 or 17.9 samples receives a
  constant 1.0, or 1.0 and −1.0 on alternate frames, for 20000 frames
- **THEN** its output SHALL never exceed 100 in magnitude, the level a constant input settles at

#### Scenario: Feedback stays bounded while the cutoff is modulated

- **WHEN** a feedback comb at 48 kHz with `resonance` 1.0 has its `cutoff` switched between 0.85 and 0.87 on every
  frame while it receives 2000 frames of 1.0 and −1.0 followed by silence, for 20000 frames
- **THEN** its output SHALL never exceed 100 in magnitude

#### Scenario: A delay that is not a number becomes the shortest delay

- **WHEN** a feedback comb with gain 0.0 whose delay is set to NaN receives an impulse of 1.0 followed by silence
- **THEN** it SHALL output 1.0 at frame 1 and 0.0 on the frames either side

#### Scenario: Lengthening the delay mid-stream keeps held samples in order

- **WHEN** a feedback comb with a 2-sample delay and gain 0.0 has received 1.0 at frame 0 and -0.5 at frame 1, and its delay is then set to 4 samples before four frames of silence
- **THEN** it SHALL output 1.0 at frame 4 and -0.5 at frame 5, and 0.0 on frames 2 and 3

#### Scenario: Delay changes do not allocate

- **WHEN** a prepared comb filter's `cutoff` moves across its whole range while rendering
- **THEN** rendering SHALL perform zero memory allocations

### Requirement: Cutoff spans the audible range

The filter's `cutoff` control SHALL map 0..1 to 20 Hz..20 kHz, evenly in pitch, for every algorithm. An algorithm that cannot reach a frequency at the current sample rate SHALL use the highest it can. An unset `cutoff` SHALL give 400 Hz.

#### Scenario: The control's ends and thirds are decades

- **WHEN** a filter receives `cutoff` 0, 1/3, 2/3 and 1
- **THEN** its algorithm SHALL be asked for 20 Hz, 200 Hz, 2 kHz and 20 kHz

#### Scenario: An unset cutoff is 400 Hz

- **WHEN** an impulse passes a comb filter at a sample rate of 4 kHz whose `cutoff` is unset
- **THEN** it SHALL return after 10 samples, the period of 400 Hz

### Requirement: Non-finite filter inputs do not enter the filter state

A `filter` SHALL read a non-finite audio sample as 0.0, and a non-finite `cutoff`, `resonance` or `gain` as the declared default of that input, on that frame only, for every algorithm.

#### Scenario: One broken audio sample is heard as silence

- **WHEN** one NaN or infinite audio sample enters a biquad, Moog or comb filter
- **THEN** the render SHALL equal the one with 0.0 in its place

#### Scenario: A broken control value reads as the default

- **WHEN** one NaN or infinite value enters `cutoff`, `resonance` or `gain`
- **THEN** the render SHALL equal the one with that input's default in its place

### Requirement: A biquad stays bounded while its settings change

The biquad SHALL keep the frequency response of its static settings. Its output SHALL stay bounded when `cutoff`, `resonance` and `gain` change on any frame and by any amount, and ringing from a high resonance SHALL NOT burst out when `resonance` falls in the high-pass and peaking modes. The low-pass mode SHALL keep its resonance while `resonance` is modulated.

#### Scenario: Cutoff jumps between the ends of its range

- **WHEN** full-scale noise passes a biquad at 44.1 kHz whose `cutoff` jumps between 0.0 and 1.0 every 110 frames for one second, in every mode, at a Q of 0.1, 0.707 and 10
- **THEN** its output SHALL never exceed 500 in magnitude

#### Scenario: Resonance falls under a ringing filter

- **WHEN** `resonance` falls from 1.0 to 0.0, from 1.0 to 0.1 or from 0.9 to 0.3, at once or over 20 or 100 ms, in every mode at a cutoff of 100 Hz, with a full-scale sine at 0, 0.1, 1 or 4 times the cutoff
- **THEN** the output SHALL never exceed 1.5 times the highest gain the mode has at a `resonance` of 1.0

#### Scenario: Resonance falls under a constant input

- **WHEN** `resonance` falls from 1.0 to 0.0 in high-pass mode after a constant 1.0 has settled
- **THEN** the output SHALL stay silent to within 0.000001

#### Scenario: A low-pass keeps its resonance while it is modulated

- **WHEN** `resonance` sweeps its full range at 20 Hz in low-pass mode, with a full-scale sine at the cutoff of 100 Hz
- **THEN** the output level SHALL be within 5 % of a direct-form biquad's under the same sweep

#### Scenario: Every setting moves at random

- **WHEN** full-scale noise passes a biquad for ten seconds while `cutoff`, `resonance` and `gain` take random values every 1, 7, 110 or 2000 frames
- **THEN** its output SHALL never exceed 50 in magnitude
