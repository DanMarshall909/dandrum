## 1. The scheduler

- [x] 1.1 [frontier] The transport and the position rule in a new crate, tests first. Done when the scenarios of "A transport in beats" pass, the uneven tempo to the frame.
- [x] 1.2 [frontier] The sorted list and notes on tracks. Done when the scenarios of "Scheduled notes start on their frame" pass with exact frames at every block size named.
- [x] 1.3 [standard] Control changes and ramps. Done when the scenarios of "Scheduled control changes happen on their frame" pass.
- [x] 1.4 [standard] Taking events back. Done when the scenarios of "Waiting events are taken back" pass.
- [x] 1.5 [frontier] Handing events over from another thread, late events and a full list. Done when the scenarios of "Late and refused events are reported" pass and a test shows that playing neither allocates nor locks.
- [x] 1.6 [standard] Stop and the fade's level. Done when the scenarios of "Stop fades out" pass with the level asserted frame by frame.
- [x] 1.7 [standard] The C interface and the CMake target. Done when a C++ test drives the crate through it and the Rust coverage gate covers the crate.
- [x] 1.8 [standard] Stop and Play end a ramp under way (owner, 2027-01-01). Done when the scenario "A ramp under way" passes.

## 2. Patch Player

- [x] 2.1 [frontier] Characterise `fillControl` as it is with tests, then add control events at a frame and ramps. Done when the scenarios of "A control input is set from a frame" pass with measured output, and the existing Patch Player tests pass unchanged.
- [x] 2.2 [standard] End a ramp from a frame. Done when the scenario "A ramp is ended" passes with measured output.

## 3. Closing

- [x] 3.1 [standard] Map every scenario in `spec-tests.map`, run the full suite, run mutation tests on the crate, and get an independent review.
