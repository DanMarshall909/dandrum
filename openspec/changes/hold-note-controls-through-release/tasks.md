## 1. Hold through release

- [x] 1.1 [standard] Test first: pitch and velocity stay after a note-off, slide does not, and a reset clears them.
- [x] 1.2 [standard] Keep the values in the engine and in the reference renderer.

## 2. Verification

- [x] 2.1 Sync the delta spec, map its scenarios and record the changed renders in the baseline.
- [x] 2.2 Run cargo test, clippy, coverage gate, spec-coverage, CMake build and CTest.
- [ ] 2.3 Owner decision after listening.
- [x] 2.4 Independent completion review PASS on 73c67ca9.
- [ ] 2.5 Push after the owner accepts, and update #62.
