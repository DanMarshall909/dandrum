## 1. Fractional comb delay

- [x] 1.1 [frontier] Test first: half- and quarter-sample delays split an impulse over two frames with known weights;
      cutoff keeps a fractional delay; a 3 kHz comb at 44.1 kHz peaks at 3 kHz.
- [x] 1.2 [frontier] Read the comb line by linear interpolation; keep whole-sample delays exact and allocation-free.
- [x] 1.3 [standard] Test first, then fix: a delay that is not a number becomes the shortest delay.
- [x] 1.4 [standard] Guard: at full resonance no fractional delay exceeds the level a whole-sample delay settles at.
- [x] 1.5 [frontier] Test first, then fix (review finding): the comb stays bounded while its cutoff is modulated every
      frame at full resonance. Lagrange interpolation failed this and was replaced by linear.

## 2. Spec and test corrections

- [x] 2.1 [standard] Correct the comb peak and notch scenarios and prove them with exact levels.
- [x] 2.2 [mechanical] Assert an audible release tail in the nested-poly release test.

## 3. Verification

- [x] 3.1 Sync the delta specs and map every new or changed scenario in `spec-tests.map`.
- [x] 3.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [ ] 3.3 Independent completion review PASS, merge, update #62.
