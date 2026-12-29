## 1. Stability

- [x] 1.1 [frontier] Test first: noise through a biquad whose cutoff jumps, in every mode at three Q values.
- [x] 1.2 [frontier] Replace the direct form with a state-variable filter.
- [x] 1.3 [frontier] Test first: falling resonance, and every setting at random. Fade the ringing with the resonance,
      which the review of ad8f89ca found missing.

## 2. Verification

- [x] 2.1 Sync the delta spec and map its scenario in `spec-tests.map`.
- [x] 2.2 Run cargo test, clippy, coverage gate, spec-coverage, CMake build and CTest.
- [ ] 2.3 Owner decision on the cost in design decision 4.
- [x] 2.4 Independent completion review PASS on bdf56768.
- [ ] 2.5 Push after the owner accepts, and update #62.
