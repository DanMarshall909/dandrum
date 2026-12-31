## 1. The contract in the groovebox

- [x] 1.1 [standard] Tests first: state as an object, the state call, note calls and their answers, refusals
- [x] 1.2 [standard] Tests first: a quiet screen's notes end after 2 seconds; a heartbeat keeps them; other holders' notes stay
- [x] 1.3 [standard] `screen::NoteSession`, state object and call names in `GrooveboxScreen`; the window forwards calls

## 2. One page-side call script

- [x] 2.1 [standard] Move the generic call script to `src/juce-web/NativeFunctionBootstrap.h`; the plugin bridge composes it; its test still passes

## 3. The page

- [x] 3.1 [standard] Tests first: engine side (host selection, calls, heartbeat, silent engine), page tests on calls
- [x] 3.2 [standard] `src/engine/` and `src/components/`, Trigger's host selection and note client, rebuilt `dist/`
- [x] 3.3 [mechanical] A test that components do not import the engine side; the contract test compares the new names

## 4. Finish

- [x] 4.1 [mechanical] README of `web/groovebox`, the main spec (the instrument skill was read and is still accurate)
- [x] 4.2 [standard] Check in the running app that a pad still stores its note and the state still shows
- [ ] 4.3 [standard] Map scenarios, validate, CTest, independent review
