## 1. Default on every channel

- [x] 1.1 [standard] Test first: an unconnected two-channel control input reads its default on both channels.
- [x] 1.2 [standard] Fill every channel of the port from the default.

## 2. Verification

- [x] 2.1 Sync the delta spec, map its scenario and record the changed renders in the baseline.
- [x] 2.2 Run cargo test, clippy, coverage gate, spec-coverage, CMake build and CTest.
- [x] 2.3 Owner accepted on 2026-12-29.
- [x] 2.4 Independent completion review PASS on 7737b4df.
- [x] 2.5 Pushed as part of 45400074; #62 updated.
