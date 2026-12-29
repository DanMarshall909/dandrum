## 1. Defects, each with a test that failed first

- [x] 1.1 [standard] Connected sidechain at 0.0.
- [x] 1.2 [standard] Dry signal of `spectral_processor.mix`.
- [x] 1.3 [standard] Odd `fft_size`. Zero and negative sizes were already refused; the test keeps that.
- [x] 1.4 [standard] Non-finite filter inputs.
- [x] 1.5 [standard] Empty definitions named like a built-in.
- [x] 1.6 [standard] Delay line at its maximum delay and next to the newest sample.

## 2. Specs and tests

- [x] 2.1 [standard] Correct the crossover, cubic and clamp values, with tests that measure them.
- [x] 2.2 [standard] Replace the tests that could not fail; prove the C function guards by injecting faults.
- [x] 2.3 [mechanical] One definition of the filter spike's cutoff curve.

## 3. Verification

- [x] 3.1 Sync the delta specs and map their scenarios in `spec-tests.map`.
- [x] 3.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [x] 3.3 Independent completion review PASS, push, update #62.
      Review FAIL on 7d4d4bfd: an uncabled sidechain port of a `poly` voice counted as connected. PASS on c2b9445b; its
      one wording finding is applied here, with no code change. CTest fails only `slint-library-inventory` and
      `trigger-native-ui`, as before.
