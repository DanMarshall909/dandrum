## ADDED Requirements

### Requirement: Prepared instrument exposes latency attribution report

A prepared kernel instrument SHALL expose a structured latency attribution report listing nonzero-latency module contributors (including their containing poly region, own latency, accumulated latency, and critical-path membership), compiler-inserted compensation summaries, total root latency in samples, and prepared sample rate.

#### Scenario: Prepared latency report attributes convolution and compensation branches

- **WHEN** a graph containing a latency-bearing `convolution` module in parallel with a dry path is prepared
- **THEN** `PreparedKernelInstrument::latency_report()` SHALL report `total_samples` equal to the convolution latency, mark the convolution contributor as `on_critical_path = true` with its `own_samples`, exclude zero-latency non-critical branches from critical-path attribution, and include the dry-path compensation delay
