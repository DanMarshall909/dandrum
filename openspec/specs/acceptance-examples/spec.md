## Purpose

Specify YAML acceptance examples that demonstrate useful instruments and effects built from primitives, composites, scripts, presets, and explicit graph routing.

## Requirements

### Requirement: Acceptance examples validate platform capability incrementally

The engine SHALL provide YAML acceptance examples that demonstrate useful instruments and effects built from primitives,
composites, scripts, presets, and explicit graph routing.

Acceptance examples SHALL avoid special-purpose Rust instrument modules. An 808-style kick, for example, should be a
YAML composite or patch built from reusable primitives, not a `kick_808` primitive.

#### Scenario: Each completed example loads and renders

- **WHEN** a completed acceptance example YAML patch is loaded by the engine
- **THEN** loading SHALL succeed without validation errors
- **AND** the patch SHALL render deterministically for fixed render settings and fixed inputs

### Requirement: First proof is synthetic 808-style kick

The first acceptance example SHALL demonstrate a synthetic 808-style kick using only reusable primitives and/or
composites.

The example may require:

- oscillator or resonant low-frequency body source
- pitch/control envelope behaviour
- impulse or noise click
- gain/VCA-style amplitude control
- mixer
- audio output

#### Scenario: 808 kick composite renders

- **WHEN** the 808 kick composite receives a trigger event
- **THEN** it SHALL produce a deterministic low-frequency decaying kick-like signal with an initial transient

#### Scenario: 808 kick does not require samples

- **WHEN** the 808 kick example is inspected
- **THEN** it SHALL NOT require a sample asset to produce its core sound

### Requirement: Synthetic snare follows after kick primitives are proven

A later acceptance example SHALL demonstrate a synthetic snare using a tone/body source, noise component, explicit
envelope/control routing, VCA-style gain control, and mixer.

#### Scenario: Snare composite renders

- **WHEN** the snare composite receives a trigger event
- **THEN** it SHALL produce a deterministic snare-like signal combining tonal body and noise content

### Requirement: Closed/open hi-hat pair follows after noise/filter/envelope routing is proven

A later acceptance example SHALL demonstrate closed and open hi-hat variants using noise or other supported
metallic/noisy sources, explicit filtering, and short/long amplitude contours.

#### Scenario: Closed hi-hat renders shorter than open hi-hat

- **WHEN** closed and open hi-hat examples are rendered with the same trigger timing
- **THEN** the closed variant SHALL decay faster than the open variant according to documented parameters

### Requirement: Subtractive synth voice depends on oscillator capability

A subtractive synth voice example SHALL only use oscillator waveforms that the engine explicitly supports.

#### Scenario: Subtractive synth voice produces note

- **WHEN** the subtractive synth composite receives a note-on event with pitch and velocity
- **THEN** it SHALL produce a deterministic pitched tone shaped by amplitude and filter control routing

#### Scenario: Unsupported waveform is not assumed

- **WHEN** the oscillator module does not support a waveform required by the example
- **THEN** the example SHALL be changed or oscillator waveform support SHALL be implemented and tested first

### Requirement: Sampler voice remains explicit and optional

A sampler voice acceptance example SHALL demonstrate sample playback as an explicit graph feature, not as hidden
behaviour inside drum, synth, or preset containers.

#### Scenario: Sampler voice plays sample

- **WHEN** the sampler voice composite receives a note-on or trigger event
- **THEN** it SHALL play the configured sample through explicit pitch, amplitude, and output routing

#### Scenario: Sampler asset is declared

- **WHEN** the sampler voice uses a sample
- **THEN** the sample SHALL be declared through the patch asset system

### Requirement: Effects rack uses existing effect modules

An effects rack example SHALL demonstrate routing through existing effect modules such as filter, echo, reverb,
saturation, dynamics, convolution, splitter, mixer, and gain where supported.

#### Scenario: Effects rack processes audio

- **WHEN** an audio signal is sent through the effects rack composite
- **THEN** the rendered output SHALL differ from the dry input according to documented parameters

### Requirement: Script event/control mapping example

A script acceptance example SHALL demonstrate event/control transformation without audio-rate DSP.

#### Scenario: Script maps velocity to control

- **WHEN** a note-on event is processed by a script module that maps velocity to a control output range
- **THEN** the control output SHALL reflect the mapped velocity deterministically

#### Scenario: Script example has no audio output port

- **WHEN** the script module in the example is inspected
- **THEN** it SHALL expose event/control outputs only, not audio-rate outputs

### Requirement: Drum-machine dogfood uses generic routing

A drum-machine acceptance example SHALL demonstrate generic event-routing primitives triggering explicitly declared
downstream voice composites. It SHALL NOT require a `drum_machine` or `drum_pad` Rust primitive.

#### Scenario: Generic routing triggers connected drum voice

- **WHEN** a configured incoming note/event reaches the drum-machine dogfood patch
- **THEN** generic event routing SHALL deliver the event to the connected voice composite

#### Scenario: Event routing alone produces no audio

- **WHEN** event-routing modules have no downstream audio-generating modules connected
- **THEN** rendering SHALL produce no audio solely because the routing modules received events

### Requirement: Drum-machine acceptance example exposes multiple stereo outs

A drum-machine acceptance example SHALL demonstrate a drum kit patch or composite with a main stereo mix plus additional
named stereo output pairs for selected voices or voice groups, routed through explicit YAML connections.

#### Scenario: Drum-machine example exposes separate stereo outs

- **WHEN** the drum-machine acceptance example is inspected
- **THEN** it SHALL expose a main stereo output pair and at least one additional named stereo output pair

#### Scenario: Drum-machine example routes voices to separate outputs

- **WHEN** the drum-machine acceptance example is rendered with MIDI note events
- **THEN** selected voices or voice groups SHALL be routable to distinct stereo outputs without requiring a drum-specific
  Rust primitive

### Requirement: Simple polyphonic synth dogfood uses generic primitives

A simple polyphonic synth acceptance example SHALL demonstrate note event input, voice allocation, note-to-control,
oscillator/filter/envelope/VCA composition, modulation where supported, and explicit output routing. It SHALL NOT require
a `poly_synth` Rust primitive.

#### Scenario: Polyphonic synth example renders note events

- **WHEN** the simple polyphonic synth example receives note-on events
- **THEN** it SHALL render deterministic pitched audio through explicit YAML modules and composites

#### Scenario: Polyphonic synth example is readable

- **WHEN** the simple polyphonic synth example is inspected
- **THEN** its modules, ports, parameters, presets, and connections SHALL be readable from YAML and discoverable metadata

### Requirement: Acceptance examples are staged

Acceptance examples SHALL be added in an order that proves the platform incrementally.

#### Scenario: First example completed before broad library

- **WHEN** the first acceptance example is implemented
- **THEN** it SHALL focus on one synthetic 808-style kick before adding broader drum, synth, sampler, or effects
  libraries

### Requirement: TB-303 acid acceptance example sustains an evolving filter spectrum

The TB-303 acid acceptance example SHALL retain meaningful spectral energy through the middle of a held note and SHALL continue evolving toward a darker late-note spectrum instead of collapsing immediately to a static fundamental.

#### Scenario: Held unaccented note retains mid-decay brightness

- **WHEN** the TB-303 acid example renders a held unaccented note at 48 kHz
- **THEN** its Hann-windowed spectral centroid around 500 ms SHALL remain at or above 500 Hz
- **AND** the later centroid around 750 ms SHALL be at least 10 percent lower than the mid-decay centroid
- **AND** the rendered samples SHALL remain finite

### Requirement: TB-303 acid acceptance example drives deliberate resonance

The TB-303 acid acceptance example SHALL drive its resonant low-pass filter through an explicit non-zero resonance control rather than relying on the filter primitive's zero-resonance default.

#### Scenario: Acid patch declares a resonance route

- **WHEN** the TB-303 acid example is loaded and its cables are inspected
- **THEN** a control output SHALL be connected to the filter's `resonance` port
- **AND** that route SHALL provide a non-zero value during a held note

### Requirement: TB-303 acid accent changes level and timbre

The TB-303 acid acceptance example SHALL use note velocity to make accented notes both louder and brighter than unaccented notes while preserving finite output.

#### Scenario: Accented note is louder and brighter

- **WHEN** otherwise identical held notes are rendered at MIDI velocities 80 and 120
- **THEN** the accented note's RMS level SHALL be at least 10 percent greater
- **AND** the accented note's mid-decay spectral centroid SHALL be greater
- **AND** both renders SHALL contain only finite samples

### Requirement: A playable TB-303 follows the recordings of a real one

`examples/patches/tb303.yaml` SHALL be a monophonic TB-303 for Dandrum Patch Player, with knobs for tuning, waveform, cutoff, resonance, envelope modulation, decay, accent, slide time and level. From `cutoff` to `accent` a knob SHALL do what the hardware's does at the same position. Tone and fade SHALL follow recordings of the hardware.

#### Scenario: Notes have the harmonics of a TB-303

- **WHEN** six notes recorded from a TB-303, dark to bright, saw and square, plain and accented, are played with the same knobs
- **THEN** their first 12 harmonics SHALL be within 2 dB of the recording, 100 ms and 600 ms in

#### Scenario: A held note fades and a released one ends

- **WHEN** a note is held for a second without envelope modulation or resonance and then released
- **THEN** it SHALL lose 2.5 to 3.5 dB from 400 ms to 900 ms, and be silent 100 ms after its release

#### Scenario: The default level does not clip

- **WHEN** an accented note plays at the default level, with waveform, cutoff, resonance, envelope modulation and accent each at either end
- **THEN** it SHALL be audible and peak below full scale

#### Scenario: The level knob

- **WHEN** `level` is at its bottom or its top
- **THEN** the patch SHALL be silent, or 4.4 dB louder than at its default

#### Scenario: The tuning knob moves in semitones

- **WHEN** `tune` is 12
- **THEN** a note SHALL sound an octave higher

#### Scenario: The TB-303 plays in Dandrum Patch Player

- **WHEN** the player opens the patch and the host sends a note
- **THEN** every control SHALL appear as a bindable port, and the note SHALL sound on both sides

### Requirement: The playable TB-303 is phrased by velocity and overlap

A note at velocity 100 or more SHALL be accented: it starts louder, brighter when `accent` is up, and always has the shortest filter decay. Below that, velocity SHALL change nothing. A note that starts before the last one ends SHALL slide to its pitch without restarting the envelopes. Any other note SHALL start afresh, without a gap in the sound.

#### Scenario: Velocity switches the accent

- **WHEN** notes play at velocities 1, 99, 100 and 127
- **THEN** the first two SHALL be equal, the last two SHALL be equal, an accent SHALL start 2 to 8 dB louder, and a full accent SHALL be brighter

#### Scenario: Accented notes ignore the decay knob

- **WHEN** `decay` goes from 0 to 1
- **THEN** a plain note SHALL stay bright for longer and an accented note SHALL change by less than 0.25 dB

#### Scenario: Overlapping notes slide

- **WHEN** a second note starts 10 ms before the first ends, or 10 ms after
- **THEN** only the first SHALL glide, and only the second SHALL open the filter again

#### Scenario: Slides and accents combine

- **WHEN** a slide leads into or out of an accented note
- **THEN** an accent SHALL make the note louder, start at most 1.5 dB darker, and its end SHALL NOT open the filter again

#### Scenario: The slide knob sets the glide

- **WHEN** `slide_ms` is 1, 22 or 100
- **THEN** each SHALL glide more slowly than the one before, and 22 SHALL be the default

#### Scenario: Back-to-back notes do not drop out

- **WHEN** a note starts on the frame where the last one ends
- **THEN** the level SHALL NOT dip by more than 1 dB

### Requirement: The playable TB-303 returns to a held key

The playable TB-303 SHALL slide back to the newest key still held when a newer one is released, and SHALL end with the last key.

#### Scenario: A tapped key returns to the held one

- **WHEN** a key is held while another is tapped, and is then released
- **THEN** the held note SHALL sound again after the tap, and the sound SHALL end 100 ms after its own release

### Requirement: The playable TB-303 follows the original's oscillator and accent circuits

The playable TB-303 SHALL use the saw and square modelled on the original's circuit. Its accent SHALL sweep the filter through `accent_sweep`, set by the `resonance` knob, and SHALL add loudness only above a threshold.

#### Scenario: Accents in a row climb

- **WHEN** four accented sixteenths play at 120 bpm with `resonance` and `accent` up
- **THEN** the fourth SHALL be at least 2 dB brighter than the first, plain notes SHALL stay alike, and without resonance accents SHALL climb less than half as much

#### Scenario: Resonance softens the accent

- **WHEN** a full accent plays with `resonance` at 0 and at 1
- **THEN** its start SHALL be at least 4 dB less bright at 1

#### Scenario: Small accents add no loudness

- **WHEN** accented notes play with `accent` at 0.25, 0.5, 0.75 and 1
- **THEN** they SHALL start within 0.2 dB of a plain note at 0.25, and 1.3, 3.3 and 4.8 dB louder at the others, within 1 dB

#### Scenario: The square changes with pitch

- **WHEN** the square plays one octave and three octaves above a low C
- **THEN** its second harmonic SHALL be at least 3 dB stronger on the higher note

### Requirement: The playable TB-303 has adjustable imperfections

The playable TB-303 SHALL have `drift` (pitch and cutoff wander), `noise` (hiss into the filter) and `variation` (how far the machine picked by `unit`, 1 to 16, strays in tuning, cutoff, resonance, envelope modulation and decay). All three SHALL start at 0, where they change nothing.

#### Scenario: Imperfections are off at 0

- **WHEN** `drift`, `noise` and `variation` are at 0
- **THEN** every `unit` SHALL give the same samples

#### Scenario: Imperfections can be turned up

- **WHEN** one of them goes from 0 to 0.5 and to 1
- **THEN** the sound SHALL change, and more so at 1, two units SHALL differ, and one unit SHALL sound the same every time

#### Scenario: Imperfect notes stay in tune

- **WHEN** a note plays for 10 s with `drift` at 1, or on each unit with `variation` at 1
- **THEN** its pitch SHALL stray up to 0.27 of a semitone with `drift` and 0.21 with `variation`, and no further

#### Scenario: Drift and variation reach the filter

- **WHEN** a note plays with `drift` at 1, or on each unit with `variation` at 1
- **THEN** `drift` SHALL move the cutoff, and units SHALL differ in cutoff, resonance, envelope modulation and decay
