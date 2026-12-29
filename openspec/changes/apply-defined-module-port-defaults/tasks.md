## 1. Defaults of a defined module

- [x] 1.1 [standard] Test first: an instance renders with the module's default, an override and a cable replace it.
- [x] 1.2 [standard] Apply public defaults when any definition is expanded, not only the root.
- [x] 1.3 [standard] Test that the outermost default wins and unmapped ports keep the inner default.

## 2. Verification

- [x] 2.1 Sync the delta spec, map its scenarios and confirm that no recorded render changes.
- [ ] 2.2 Run cargo test, clippy, coverage gate, spec-coverage, CMake build and CTest. Passed: cargo test and
      spec-coverage. Outstanding: the CMake build and CTest, which need JUCE's native packages, and clippy and the
      coverage gate on the project's usual toolchain; Rust 1.100 reports only lines this change does not touch.
- [ ] 2.3 Independent completion review.
