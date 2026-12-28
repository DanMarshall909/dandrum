## 1. Threshold in dBFS

- [x] 1.1 [frontier] Test first: at several frame sizes a sine 1 dB above the threshold passes and one 1 dB below is
      silent; the same for a constant and for a signal at Nyquist.
- [x] 1.2 [frontier] Compare bins with the threshold relative to full scale.
- [x] 1.3 [standard] Restate the module-level threshold tests in dBFS.

## 2. Verification

- [x] 2.1 Sync the delta spec and map its scenarios in `spec-tests.map`.
- [ ] 2.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [ ] 2.3 Independent completion review PASS, push, update #62.
