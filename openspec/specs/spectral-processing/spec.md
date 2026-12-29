## Purpose

Specify the spectral processor module for FFT-based effects using overlap-add STFT processing.

## Requirements

### Requirement: Spectral processor applies FFT-based effects

The system SHALL include a `spectral_processor` built-in module type that processes audio through an overlap-add STFT (
short-time Fourier transform) pipeline with configurable frame size and hop size, allowing spectral-domain
modifications.

#### Scenario: Spectral processor passes audio through with no modification

- **WHEN** a `spectral_processor` is configured with `mode: passthrough`
- **THEN** the output audio SHALL be within −60 dB of the input audio (round-trip transparency)

#### Scenario: Spectral gate suppresses bins below threshold

- **WHEN** a `spectral_processor` is configured with `mode: gate` and `threshold` −40
- **THEN** frequency bins with a level below −40 dBFS SHALL be attenuated by at least 20 dB

#### Scenario: Spectral processor exposes control inputs for parameters

- **WHEN** querying the built-in registry for the `spectral_processor` module type
- **THEN** it SHALL have an `audio_in` (Audio) input and an `audio_out` (Audio) output

### Requirement: Spectral processing handles real signals correctly

The spectral processor SHALL preserve clean signals in passthrough mode and handle silence without artifacts.

#### Scenario: Spectral processor does not produce artifacts in passthrough

- **WHEN** a sinusoidal signal is processed through a `spectral_processor` in `mode: passthrough` with 2048-frame STFT
  and 50% overlap
- **THEN** the output THD+N SHALL be below −60 dB relative to the input

#### Scenario: Spectral processor handles edge case inputs

- **WHEN** a silent (all-zero) signal is processed through a spectral processor
- **THEN** the output SHALL be all zeros

### Requirement: Implementation approach

The spectral processing SHALL use real FFT, Hann windowing, 50% overlap, and overlap-add resynthesis.

#### Scenario: STFT uses 50% overlap

- **WHEN** the spectral processor is initialized with frame size N
- **THEN** the hop size SHALL be N/2

### Requirement: The spectral gate threshold is a level in decibels

`spectral_processor.threshold` SHALL be a control input in decibels relative to full scale (dBFS), with a range of −100 to 0 and a default of −40. At every even frame size a sine of amplitude 1.0 centred on a frequency bin, and a constant 1.0, SHALL read 0 dBFS. In `gate` mode the module SHALL silence every bin whose level is below the threshold as delivered, after clamping to that range.

#### Scenario: The threshold means the same level at every even frame size

- **WHEN** a sine centred on a bin, a constant or a signal alternating at the Nyquist frequency passes a gate at −40 dBFS with a frame size of 64, 256 or 2048
- **THEN** at an amplitude of −41 dBFS the output SHALL be silent
- **AND** at an amplitude of −39 dBFS the settled output SHALL equal the input delayed by the module's latency

#### Scenario: An unconnected threshold gates at −40 dB

- **WHEN** a `spectral_processor` in `gate` mode with no cable into `threshold` receives a constant signal of 1/128, about −42 dBFS
- **THEN** the output SHALL be silent
- **AND** a constant signal of 1/64, about −36 dBFS, SHALL be resynthesised unchanged after the module's latency

#### Scenario: A threshold below the signal lets it through

- **WHEN** a constant signal of 1/128 is received with `threshold` at −100 dB
- **THEN** the output after the module's latency SHALL equal the signal resynthesised unchanged

#### Scenario: A threshold above the range reads as 0 dB

- **WHEN** `threshold` receives `40` and the signal's non-zero bins have levels just above 0 dBFS
- **THEN** the output after the module's latency SHALL equal the signal resynthesised unchanged
- **AND** a signal just below 0 dBFS SHALL be silenced

### Requirement: The spectral mix blends signals of the same age

`spectral_processor.mix` SHALL blend the processed signal with the input delayed by the module's latency, `fft_size` − 1 samples, so that both arrive on the same frame.

#### Scenario: A partly dry passthrough has no comb filtering

- **WHEN** a signal passes a `spectral_processor` in `passthrough` mode with `mix` at 0.0 or 0.5
- **THEN** the settled output SHALL equal the input `fft_size` − 1 frames earlier

### Requirement: The spectral frame size is a positive even number

Frames overlap by half, so preparation SHALL reject an `fft_size` that is odd, zero or negative with a diagnostic naming the parameter, and SHALL NOT replace it with the default.

#### Scenario: A frame size that cannot resynthesise is refused

- **WHEN** a `spectral_processor` is prepared with an `fft_size` of −4, 0, 1, 3 or 255
- **THEN** preparation SHALL fail with a diagnostic naming `fft_size`
