## ADDED Requirements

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
