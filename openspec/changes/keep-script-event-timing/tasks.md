## 1. Event timing

- [x] 1.1 [standard] Test first: timing at several block sizes, order across ports, moved, clamped and new events.
- [x] 1.2 [standard] Carry the offset into and out of scripts.
- [x] 1.3 [mechanical] Describe `offset` in `docs/script-modules.md`.
- [x] 1.4 [frontier] Apply notes to `poly` voices at their own frame, which review of 164e9ed8 found was missing. Prove it
      by comparing scripted notes with the same notes from MIDI.

## 2. Verification

- [x] 2.1 Sync the delta spec and map its scenarios in `spec-tests.map`.
- [ ] 2.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [ ] 2.3 Independent completion review PASS, push, update #62.
