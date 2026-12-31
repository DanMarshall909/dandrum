## 1. Messages

- [x] 1.1 [standard] `GrooveboxScreen`: state text from a `View`, with tests for track, playing and recording
- [x] 1.2 [standard] `GrooveboxScreen`: read a note message; refuse unreadable text and out-of-range values, with tests
- [x] 1.3 [standard] Test that a pad note through the keyboard state is heard on the selected track and recorded on the playing step

## 2. The page

- [x] 2.1 [standard] `web/groovebox` package: `pads.mjs` with layout, bank, velocity and key mapping, test first
- [x] 2.2 [standard] React page: pads, bank control, state line, pointer and key handling, silent preview without a host
- [x] 2.3 [mechanical] Build the page and check in `web/groovebox/dist`

## 3. The window

- [x] 3.1 [standard] Pads window hosting the page, sending state and receiving notes, ending held notes on close
- [x] 3.2 [standard] Pads button in the panel, absent without a browser
- [x] 3.3 [mechanical] CMake: binary data, browser definitions for the app, page tests in CTest

## 4. Around it

- [x] 4.1 [mechanical] `./demo groovebox-pads` browser preview in `scripts/demos.json`, launcher tests and README
- [x] 4.2 [mechanical] Document the messages in `README.md` and the `dandrum-instrument` skill's list of what is possible
- [x] 4.3 [standard] Check in the running app that the Pads window shows the page, receives the state and stores a pad's note on a step; record the evidence (issue #63). Sound was not listened to: the automated test covers the note reaching the selected track
- [x] 4.4 [standard] Map scenarios in `spec-tests.map`, validate, full relevant CTest, independent review
