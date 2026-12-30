## 1. Core (Rust)

- [x] 1.1 [standard] Patterns, playback, MIDI and recording, with tests.
- [x] 1.2 [standard] YAML projects, with tests.
- [x] 1.3 [standard] CLAP host, tested against Dandrum's CLAP plugins.

## 2. App (JUCE)

- [x] 2.1 [standard] CLAP as a JUCE plugin format; chains of both formats.
- [x] 2.2 [standard] Devices, projects with plugin state.
- [x] 2.3 [standard] Panel.
- [x] 2.4 [mechanical] Build targets, demo entry, README.

## 3. Verification

- [x] 3.1 Sync the spec and map the scenarios.
- [x] 3.2 Rust tests, clippy and coverage, spec-coverage, CMake build and CTest.
  CTest leaves two failures that were there before: `slint-library-inventory` and `trigger-native-ui`. The C++ test covers the CLAP part of `ffi.rs`.
- [x] 3.3 Independent completion review PASS, push.
  Two reviews asked for changes first. `3327807c` passed and is on `main`.
- [ ] 3.4 Owner plays it with a MIDI controller and opens plugin editors.
