## Why

The comb filter rounds its delay to whole samples, so it is out of tune wherever one period of the comb frequency is
not a whole number of samples (GitHub #62). At 44.1 kHz a 3 kHz comb gets a 15-sample delay and sounds at 2940 Hz, 35
cents flat; the error grows with pitch. A plugin developer expects a tuned comb to follow its frequency control.

The `filter-module` spec also lists comb peaks and notches at 250, 500, 750 Hz for a 2 ms delay. A 2 ms comb has its
peaks at multiples of 500 Hz; neither scenario is mapped to a test.

## What Changes

- The comb delay is the exact period of the comb frequency, in fractional samples. A whole-sample delay is still
  exact. Between samples the comb weighs the two neighbouring samples linearly, which keeps a feedback comb bounded
  however fast its cutoff is modulated.
- The comb peak and notch scenarios state the correct frequencies and levels and are mapped to tests.
- A delay request that is not a number becomes the shortest delay instead of producing NaN.
- Test-only: the nested-poly release test asserts that the release tail is audible.

- Test-only: the C++ smoke test's first onset sample is re-pinned from 0.999942 to the measured 0.999935. Both are
  inside its 1e-5 tolerance; the drift predates this change and is unrelated to the comb.

No checked-in patch uses `algorithm: comb`, so no render baseline changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `filter-module`: fractional comb delay; corrected comb peak and notch scenarios.

## Impact

- `src/rust-engine/src/filter/comb.rs` and its tests; the two places that construct a comb.
- `openspec/specs/filter-module/spec.md`, `spec-tests.map`.
