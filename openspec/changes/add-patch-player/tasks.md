## 1. Engine

- [x] 1.1 [standard] Open a patch, list its ports and prepare it through the C API, with errors that name modules.

## 2. Plugin

- [x] 2.1 [standard] Render a patch from host audio, MIDI and knobs without allocating.
- [x] 2.2 [standard] Load, reload, bind, save and restore.
- [x] 2.3 [standard] Editor with a row for each port.
- [x] 2.4 [mechanical] Build targets, demo entries and README.

## 3. Verification

- [x] 3.1 Map the scenarios.
- [x] 3.2 Run cargo test, clippy, coverage gate, spec-coverage, CMake build and CTest.
- [x] 3.3 Independent completion review PASS, push.
- [ ] 3.4 Owner tries both plugins in a DAW.
