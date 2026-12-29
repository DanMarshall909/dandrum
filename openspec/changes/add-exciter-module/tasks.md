## 1. Module

- [x] 1.1 [standard] Add the `exciter` package, rebuild the seed zip and add the example effect.
- [x] 1.2 [standard] Test the harmonics, low sounds, zero amount, silence, own settings and channel count.
- [x] 1.3 [mechanical] Document the settings and record the new documents in the render baseline.

## 2. Verification

- [ ] 2.1 Run cargo test, clippy, coverage gate, spec-coverage, CMake build and CTest. Passed: cargo test and
      spec-coverage. Outstanding: the CMake build and CTest, which need JUCE's native packages, and clippy and the
      coverage gate on the project's usual toolchain; Rust 1.100 reports only lines this change does not touch.
- [ ] 2.2 Owner listens to the example in Dandrum Patch Player FX.
- [ ] 2.3 Independent completion review.
