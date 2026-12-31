## Why

The groovebox has a piano keyboard on screen and nothing shaped for drums. The owner asked for drum pads, built with React. It is also the first screen for the groovebox that is not hand-written C++, so it is the place to set the plain messages a screen uses to see and command a running instrument (`docs/vision.md`, "Two edges").

## What Changes

- A **Pads** window in the groovebox with 16 pads in a 4 by 4 grid. A pad plays one drum note on the selected track, louder the lower it is pressed, through the same path as the on-screen keyboard, so a hit is heard and can be recorded.
- Pads are numbered from the bottom left. The lowest pad is note 36 and a bank control moves all 16 up or down by 16 notes.
- The computer keys `1234`, `qwer`, `asdf`, `zxcv` play the four rows.
- The screen is a React page inside the app. It talks to the groovebox only through two plain JSON messages: the groovebox sends its state, and the screen sends note messages. The messages are documented so that a screen made with anything else can use them.
- A silent browser preview of the same page, `./demo groovebox-pads`.

Not included: pads on the DDJ-SX2 or any controller, pad lights that follow the playing pattern, drum names taken from the patch, Synth and Steps modes. `add-groovebox-pads` plans those. A build without a browser (`DANDRUM_NATIVE_ONLY`) has no Pads window.

## Capabilities

### New Capabilities
- `groovebox-pad-screen`: drum pads on screen in the groovebox, and the messages between a screen and the groovebox.

### Modified Capabilities

None.

## Impact

- `src/groovebox/`: a new screen bridge and Pads window; a button in the panel; the app now links JUCE's browser component when the build has one.
- `web/groovebox/`: a new React package with its built page checked in, as `web/sampler` does.
- `cmake/GrooveboxTargets.cmake`, `CMakeLists.txt`, `scripts/demos.json`, `README.md`, tests.
