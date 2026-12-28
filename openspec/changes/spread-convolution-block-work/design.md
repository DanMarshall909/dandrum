## Context

The output block is the sum over k of `spectrum[k blocks ago] × partition[k]`. Every term but k = 0 uses a spectrum
that is already known when the block starts to fill.

## Decisions

1. **Sum the older products while the block fills.** After n of 512 samples, `older × n / 512` of them are summed, so
   the schedule depends only on the sample position. It is the same for every host buffer size, needs no thread and
   makes offline and realtime renders identical.
2. **One partition product is the unit of work.** It costs about half a microsecond on the measured machine, too
   little to be worth splitting further.
3. **The newest product and both transforms stay on the completing sample.** Splitting them would need another block
   of latency or a non-uniform partition scheme. They cost a few microseconds per channel whatever the length.

## Alternatives

- **A background thread** adds synchronisation and a deadline of its own, and offline renders would have to wait on it.
- **Non-uniform partitions** also lower the average, but are a much larger change; the average is not the problem.
