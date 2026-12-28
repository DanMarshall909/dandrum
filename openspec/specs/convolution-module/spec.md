## Purpose

Specify what the `convolution` module renders: the whole impulse response at a fixed latency, a time-aligned wet/dry mix, and realtime-safe processing.

## Requirements

### Requirement: Convolution renders the whole impulse response

The convolution module SHALL convolve its input with every sample of its impulse response, whatever the response's length, and SHALL deliver the result delayed by exactly its declared latency of one 512-sample partition.

#### Scenario: A response longer than one partition is heard in full

- **WHEN** a unit impulse at frame 0 is rendered fully wet through an impulse response with taps 0.5 at index 0, -0.25 at index 700 and 0.125 at index 1300
- **THEN** the output SHALL be 0.5 at frame 512, -0.25 at frame 1212 and 0.125 at frame 1812, and 0.0 elsewhere

#### Scenario: Consecutive blocks overlap correctly

- **WHEN** a constant input of 1.0 is rendered fully wet through an impulse response of 600 taps each 0.01
- **THEN** the output SHALL settle at 6.0 from frame 1111 onward

### Requirement: Convolution wet and dry signals are time-aligned

The convolution module SHALL delay its dry signal by its declared latency, so that any `wet` setting mixes signals from the same input frame. With no impulse response the module SHALL output its input delayed by the declared latency.

#### Scenario: Dry signal arrives at the declared latency

- **WHEN** an impulse of 1.0 at frame 0 is rendered with `wet` 0.0
- **THEN** the output SHALL be 1.0 at frame 512 and 0.0 elsewhere

#### Scenario: Half-wet mix of a unit response equals the delayed input

- **WHEN** an impulse of 1.0 at frame 0 is rendered with `wet` 0.5 through a unit impulse response
- **THEN** the output SHALL be 1.0 at frame 512 and 0.0 elsewhere

### Requirement: Convolution is realtime-safe and resettable

The convolution module SHALL size every buffer when its impulse response is loaded and SHALL NOT allocate while rendering. Reset SHALL clear all held input, spectra and overlap so the next output is as from a new instance.

#### Scenario: A multi-partition response renders without allocation

- **WHEN** a prepared convolution with an impulse response of more than 1024 taps renders across several partitions
- **THEN** rendering SHALL perform zero memory allocations

#### Scenario: Reset clears the tail

- **WHEN** a convolution with a response longer than one partition is reset after an impulse and then fed silence
- **THEN** every output sample SHALL be 0.0

### Requirement: Convolution spreads its work across the block

The convolution module SHALL spread the partition products of earlier input blocks evenly over the samples of the block being gathered. The sample that completes a block SHALL compute at most one further product per channel, so the peak load of a callback follows its length and not the length of the impulse response alone. Spreading SHALL NOT change the latency or the rendered result beyond floating-point rounding.

#### Scenario: A short callback computes only its share

- **WHEN** a response of 41 partitions is rendered in callbacks of 32 samples
- **THEN** no callback SHALL compute more than 4 partition products

#### Scenario: A spread response matches direct convolution

- **WHEN** a signed pseudo-random signal is rendered fully wet through a signed response of several partitions
- **THEN** every output sample SHALL equal the direct time-domain convolution delayed by 512 samples, within 0.0001

#### Scenario: Reset part-way through a block leaves silence

- **WHEN** a convolution with a response of several partitions is reset part-way through a block and then fed silence
- **THEN** every output sample SHALL be 0.0
