## 1. Fractional comb delay

- [x] 1.1 [frontier] Test first: a half-sample delay spreads an impulse over four frames with known weights; a delay
      under two samples is read linearly; cutoff keeps a fractional delay; a 3 kHz comb at 44.1 kHz peaks at 3 kHz.
- [x] 1.2 [frontier] Read the comb line by four-point Lagrange interpolation, linear under two samples; keep
      whole-sample delays exact and allocation-free.
- [x] 1.3 [standard] Test first, then fix: a delay that is not a number becomes the shortest delay.
- [x] 1.4 [standard] Guard: at full resonance no fractional delay exceeds the level a whole-sample delay settles at.

## 2. Spec and test corrections

- [x] 2.1 [standard] Correct the comb peak and notch scenarios and prove them with exact levels.
- [x] 2.2 [mechanical] Assert an audible release tail in the nested-poly release test.

## 3. Verification

- [x] 3.1 Sync the delta specs and map every new or changed scenario in `spec-tests.map`.
- [x] 3.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [ ] 3.3 Independent completion review PASS, merge, update #62.
