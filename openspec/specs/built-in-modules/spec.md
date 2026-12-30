## Purpose

Specify the built-in module registry, typed ports, static parameters, and prepared DSP state.

## Requirements

### Requirement: Minimum routing and synthesis modules

The engine SHALL provide built-in modules sufficient to prove event input, pitch/control mapping, sound generation, control routing, audio/control multiplication, mixing, explicit feedback boundaries, polyphony, effects, scripting, and sampling. Audio output SHALL be expressed through root graph ports rather than an output module.

#### Scenario: Core module registry contains kernel modules

- **WHEN** the built-in module registry is initialized after this change is implemented
- **THEN** it SHALL include the existing supported modules for MIDI/event input, oscillator, gain/VCA, audio mixer, control mixer, ADSR envelope, LFO, filter, sampler, note-to-rate, dynamics, saturation, convolution, echo, reverb, frequency splitter, spectral processor, noise, impulse, multiply, note-to-control, and script modules where supported, plus the `poly` and `feedback_delay` structural primitives

#### Scenario: audio_output type is rejected

- **WHEN** a patch declares a module of type `audio_output`
- **THEN** validation SHALL fail with a diagnostic directing the author to root graph output ports

### Requirement: Built-in modules declare ports

Every built-in module SHALL declare its named input and output ports with signal type, direction, and channel count. Control input ports SHALL declare default values and range metadata where meaningful; every tunable SHALL be a control input port rather than a separate parameter.

#### Scenario: VCA module exposes audio and control ports

- **WHEN** the gain/VCA module type is inspected
- **THEN** it SHALL expose an audio input, audio output, and a compatible control input with a declared default value

#### Scenario: Tunables are ports

- **WHEN** any built-in module's tunable value (e.g. filter cutoff, echo feedback) is inspected
- **THEN** it SHALL be declared as a control input port with a default rather than as a non-connectable parameter

#### Scenario: Generic builtin resolves arbitrary channel count

- **WHEN** a channel-independent builtin such as gain or mixer is instantiated with six channels
- **THEN** preparation SHALL allocate and process six channel buffers through the same logical ports

#### Scenario: Intrinsically stereo builtin rejects unsupported width

- **WHEN** echo or reverb is instantiated with a channel count greater than two
- **THEN** static resolution SHALL fail with a diagnostic listing the supported mono and stereo channel counts

### Requirement: Built-in modules declare static parameters

Every built-in module type that requires compile-time configuration (channel counts, maximum delay length, FFT size, resource references) SHALL declare typed static parameters in the Rust module registry, distinct from its ports.

#### Scenario: Built-in static declarations are registered

- **WHEN** the built-in module registry is initialized
- **THEN** each built-in definition SHALL expose its static parameter declarations alongside its port declarations

#### Scenario: Built-in declaration supports authoring tools

- **WHEN** a future tool or LLM authoring workflow inspects a built-in module definition
- **THEN** the definition SHALL expose enough port and static-parameter metadata to describe valid YAML declarations without reading module DSP implementation code

#### Scenario: Resource-consuming builtins declare resource kind

- **WHEN** sampler and convolution definitions are inspected
- **THEN** sampler SHALL require a `sample` resource static argument and convolution SHALL require an `impulse_response` resource static argument

### Requirement: Built-in parameter declarations are authoritative

Built-in module port and static-parameter declarations SHALL be the authoritative source for validating YAML `defaults` overrides, `static` arguments, and CLI override values targeting built-in modules.

#### Scenario: Unknown built-in override is rejected

- **WHEN** a YAML module instance or CLI override provides a default override or static argument not declared by the target built-in module type
- **THEN** validation SHALL fail with a structured diagnostic before graph preparation

### Requirement: Built-in module state uses resolved construction values

Built-in DSP state construction SHALL consume resolved typed static arguments, resource handles, and effective control defaults prepared before rendering rather than parsing raw YAML values during processing.

#### Scenario: DSP state is prepared from resolved values

- **WHEN** a built-in module instance is prepared for offline or realtime rendering
- **THEN** its DSP state SHALL be constructed from validated typed arguments and control defaults

### Requirement: Noise generator module

The engine SHALL provide a `noise` module that outputs deterministic seeded noise for synthesis and modulation.

#### Scenario: Noise module in registry

- **WHEN** the built-in module registry is queried for `noise`
- **THEN** it SHALL report an audio output port and typed static metadata for its seed

#### Scenario: Noise module render is reproducible

- **WHEN** two renders use the same seed and render settings
- **THEN** the noise output SHALL be identical

### Requirement: Impulse generator module

The engine SHALL provide an `impulse` module that converts trigger events into a documented transient signal.

#### Scenario: Impulse module in registry

- **WHEN** the built-in module registry is queried for `impulse`
- **THEN** it SHALL report an event input port and audio output port

#### Scenario: Impulse timing follows incoming event frame

- **WHEN** an impulse receives a trigger at a block-relative frame
- **THEN** the impulse output SHALL occur at that frame according to the documented impulse shape

### Requirement: Multiply module

The engine SHALL provide a `multiply` module for multiplying audio and/or control signals.

#### Scenario: Multiply module in registry

- **WHEN** the built-in module registry is queried for `multiply`
- **THEN** it SHALL report two input ports and one output port with documented signal compatibility rules

#### Scenario: Multiply performs deterministic product

- **WHEN** the multiply module receives two compatible signals
- **THEN** its output SHALL be the deterministic product of those signals

### Requirement: Note-to-control module

The engine SHALL provide a `note_to_control` module that converts note events into frequency, pitch ratio/CV,
gate/trigger, and velocity control outputs. Frequency, pitch ratio and velocity SHALL keep the value of the last note
after its note-off, so that a release sounds at the note's pitch and level.

#### Scenario: Note-to-control module in registry

- **WHEN** the built-in module registry is queried for `note_to_control`
- **THEN** it SHALL report an event input port and documented control output ports for frequency, pitch ratio/CV,
  gate/trigger, and normalized velocity

#### Scenario: A release keeps its note

- **WHEN** note 81 at velocity 127 receives its note-off
- **THEN** frequency SHALL stay at 880 Hz and velocity at 1.0 until the next note, and slide SHALL read 0

#### Scenario: No note has played

- **WHEN** no note has arrived since preparation or reset
- **THEN** frequency, pitch ratio, velocity and slide SHALL read 0

### Requirement: Oscillator waveform support is explicit

The oscillator module SHALL document its supported waveform behaviour through typed static-parameter metadata.

#### Scenario: Oscillator waveform queried

- **WHEN** the oscillator module metadata is queried
- **THEN** it SHALL report the allowed waveform enum values

#### Scenario: Unsupported waveform rejected

- **WHEN** a patch requests an unsupported oscillator waveform
- **THEN** validation SHALL reject the patch with a structured diagnostic

### Requirement: Script-backed definitions declare their interface

An author-defined script processor SHALL be declared as a named graph definition marked `implementation: script`, with explicit ports and construction-time language/source static arguments. Script node instances SHALL obtain their interface from that definition and SHALL NOT add ad-hoc instance ports.

#### Scenario: Script definition has connectable declared ports

- **WHEN** YAML declares a script-backed definition with event/control ports and inline source
- **THEN** ordinary nodes referencing that definition SHALL validate and connect through those declared ports

### Requirement: Advanced sampling primitives declare connectable registry surfaces

The built-in registry SHALL expose `sample_player`, `sample_zone_selector`, `sample_slicer`, and a thin `sample_map_player` that composes selection, playback, and bounded voice/choke behavior. Source, region, slice-table, and sample-map identities SHALL be typed static arguments. Performance values SHALL be control input ports and triggers, gates, and selected-zone messages SHALL be event ports. Audio outputs SHALL declare their channel count. An existing `sampler` patch SHALL keep its current registry contract while migration to the shared playback implementation proceeds.

#### Scenario: Region player surface is discoverable

- **WHEN** an authoring tool inspects `sample_player`
- **THEN** it SHALL find source, region, mode, interpolation, and channel static arguments; trigger and gate event inputs; pitch ratio, start offset, level, and pan control inputs; and a typed audio output

#### Scenario: Map selection surface is discoverable

- **WHEN** an authoring tool inspects `sample_zone_selector`
- **THEN** it SHALL find a sample-map static argument, note event input, variation control input, and selected-zone event output

#### Scenario: Slice player surface is discoverable

- **WHEN** an authoring tool inspects `sample_slicer`
- **THEN** it SHALL find source and slice-table static arguments, a trigger event input, slice index, pitch ratio, and level control inputs, and a typed audio output

#### Scenario: Map player declares bounded voice and choke options

- **WHEN** an authoring tool inspects `sample_map_player`
- **THEN** it SHALL find a sample-map static argument, bounded voice-count and voice-stealing arguments, a declared choke mode, a note event input, live playback control inputs, and a typed audio output

### Requirement: ADSR times are milliseconds

The `adsr` inputs `attack`, `decay` and `release` SHALL be times in milliseconds across their whole
declared range and SHALL declare the `ms` unit. A stage whose time is shorter than one frame SHALL
be skipped, and a release shorter than one frame SHALL end the envelope at the note off.

#### Scenario: A time of one is one millisecond

- **WHEN** an `adsr` with `attack: 1`, `decay: 1` and `sustain: 0.5` is gated at 1 kHz
- **THEN** its first four frames SHALL be `0.0`, `1.0`, `0.5`, `0.5`

#### Scenario: Zero attack and decay start at the sustain level

- **WHEN** an `adsr` with `attack: 0`, `decay: 0` and `sustain: 0.5` is gated
- **THEN** its first frame SHALL be `0.5`

#### Scenario: Zero release is silent at the note off

- **WHEN** an `adsr` holding a level of `1.0` with `release: 0` receives a note off
- **THEN** the frame of the note off SHALL be `0.0`

#### Scenario: Times take effect across the declared range

- **WHEN** an `adsr` runs at 1 kHz with an attack of 400 ms, a decay of 4000 ms to a sustain of
  `0.0`, or a release of 8000 ms from `1.0`
- **THEN** the attack SHALL read `0.25` after 100 frames, the decay `0.75` after 1000 frames and
  the release `0.75` after 2000 frames

### Requirement: An unconnected saturator is neutral

The `saturator` inputs `drive`, `bias` and `curve_select` SHALL be normalised inputs from 0 to 1
with defaults of `0.0`, `0.5` and `0.0`: no drive, no offset and the `tanh` curve. A `bias` of
`0.5` SHALL add no offset to the signal.

#### Scenario: An unconnected saturator adds no offset

- **WHEN** a `saturator` with no control input connected receives silence
- **THEN** its output SHALL be silence
- **AND** when it receives a constant `0.25` its output SHALL equal `tanh(0.25)`

### Requirement: A connected sidechain drives the dynamics processor

In the feed-forward topology, a `dynamics-processor` whose `sidechain_in` is fed by a module or the host, directly or through the ports of enclosing definitions and voices, SHALL measure that level on every frame, silence included. An unfed `sidechain_in` SHALL measure its default (the default of the voice's port, if it is mapped to one), or the audio input when that default is 0.0. The feedback topology measures the module's own output and SHALL ignore the sidechain.

#### Scenario: A silent sidechain does not compress

- **WHEN** audio far above the threshold passes a feed-forward `dynamics-processor` whose connected `sidechain_in` carries 0.0
- **THEN** the output SHALL equal the audio input

#### Scenario: An audible sidechain compresses

- **WHEN** the connected `sidechain_in` carries 1.0 over the default threshold of −56 dB
- **THEN** the audio SHALL be reduced to below 0.1 in magnitude

#### Scenario: A voice's sidechain port without a cable is no sidechain

- **WHEN** a `poly` voice, nested or not, maps an input port to `sidechain_in` and no cable feeds that port
- **THEN** the audio SHALL be compressed by its own level
- **AND** when a cable feeds that port 0.0 the output SHALL equal the audio input

#### Scenario: An unfed sidechain reads its default

- **WHEN** no module or host feeds a `sidechain_in` whose default is 1.0
- **THEN** the output SHALL equal the one with 1.0 connected

#### Scenario: A feedback compressor ignores the sidechain

- **WHEN** `topology` is `feedback` and the connected `sidechain_in` carries 0.0
- **THEN** the output SHALL equal the one without a connection

### Requirement: Decay carries on when its time changes

When `time_ms` of a `decay` changes while it falls, the envelope SHALL carry on from its current level at the new speed. It SHALL NOT jump, and a finished decay SHALL NOT start again.

#### Scenario: A changed time keeps the level

- **WHEN** a decay that is half over changes from 100 to 400 frames
- **THEN** its level SHALL stay on that frame, and 100 frames later the decay SHALL be three quarters over

### Requirement: Note-to-control returns to a held note

`note_to_control` SHALL sound the newest held note. When that note is released while others are held, it SHALL return to the newest of them, with that note's own velocity, `slide` at 1 and the gate still open. Releasing the last held note SHALL close the gate. A note struck again while held SHALL count once.

#### Scenario: Releases walk back through the held notes

- **WHEN** notes 69, 81 and 93 start in turn and are released newest first
- **THEN** frequency SHALL go to 880 Hz, then 440 Hz, with `slide` at 1, and only the last release SHALL close the gate

#### Scenario: Older releases change nothing

- **WHEN** an older held note is released before the newest
- **THEN** the newest SHALL sound on, and the released one SHALL NOT return

#### Scenario: A repeated note ends once

- **WHEN** a note is struck twice and released once
- **THEN** the gate SHALL close

### Requirement: Oscillator offers waveforms modelled on a circuit

`oscillator` SHALL offer `clean_saw`, a saw that folds few harmonics back down, and `transistor_square`, the square of a TB-303 after its service schematic. The square SHALL change its width and shape with the pitch, and SHALL be as loud against `clean_saw` as in recordings of the hardware. Existing waveforms SHALL NOT change.

#### Scenario: The square matches the recordings

- **WHEN** `transistor_square` and `clean_saw` play a low C
- **THEN** the levels of the square's first 12 harmonics against the saw's SHALL be within 1 dB of the recordings

#### Scenario: The square narrows with pitch

- **WHEN** the pitch rises from 32.7 Hz to 261.6 Hz
- **THEN** the pulse SHALL narrow from 61 % of a cycle to 44 %, within 3 % at each octave

#### Scenario: High notes stay clean

- **WHEN** either waveform plays at 1244.5 Hz and a sample rate of 48 kHz
- **THEN** anything between its harmonics below 10 kHz SHALL be at least 60 dB below the note

### Requirement: Drift wanders slowly at random

`drift` SHALL give a smooth random control value from -1 to 1 that heads for `rate` new values a second, or holds one at a `rate` of 0. Its static `seed` and its `variant`, rounded to a whole number, SHALL each pick another wander. The same settings SHALL always give the same values, and a new voice and a reset SHALL start over.

#### Scenario: Drift is smooth and uses its range

- **WHEN** `drift` runs through many values
- **THEN** it SHALL reach beyond 0.95 both ways, stay within 1, average about 0, and never jump

#### Scenario: Drift follows its rate

- **WHEN** `rate` is 0, 0.3 or 20
- **THEN** the value SHALL hold still, move slowly, or move at least five times further

#### Scenario: Seed and variant pick the wander

- **WHEN** two `drift` modules differ in `seed` or `variant`
- **THEN** their values SHALL be unrelated, and equal settings SHALL give equal values

#### Scenario: Drift starts over

- **WHEN** a voice is stolen or reset
- **THEN** its `drift` SHALL start from the beginning

### Requirement: Accent sweep keeps charge between accents

`accent_sweep` SHALL pass its `value` less `threshold` through the accent circuit of a TB-303. At `resonance` 0 its output SHALL follow an accent at once. At `resonance` 1 it SHALL swell and lag, and each of several close accents SHALL start from the charge the last one left. A new voice and a reset SHALL start without charge.

#### Scenario: Close accents climb

- **WHEN** four accents follow each other by 125 ms at `resonance` 1
- **THEN** each SHALL peak above the one before, and accents 3 s apart SHALL peak alike

#### Scenario: Resonance softens the start

- **WHEN** an accent starts from no charge
- **THEN** at `resonance` 0 the output SHALL jump, and at 1 it SHALL rise from 0 to a lower peak

#### Scenario: Small accents are blocked

- **WHEN** `value` is not above `threshold`
- **THEN** the output SHALL be 0 if there is no charge
