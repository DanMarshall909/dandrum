## Why

The pad screen talks to the groovebox through two messages of its own. Trigger's screens already have a contract for the same job: named calls that are answered, named events, and notes that end by themselves when a screen goes quiet. Two contracts in one repository means every later screen feature is built twice, and the groovebox's has no answers, so a screen cannot learn that a call was refused.

## What Changes

- **BREAKING** (screen messages only; no saved file changes): the events `grooveboxNote`, `grooveboxState` and `grooveboxReady` go. A screen calls `noteOn`, `noteOff`, `noteHeartbeat` and `getGrooveboxState`, as Trigger's screens call their host, and each call is answered. The groovebox sends `grooveboxStateChanged` with the state.
- A note's velocity is a number above 0 and up to 1, as in Trigger.
- Notes a screen holds end when it has sent no note and no heartbeat for 2 seconds.
- The page finds its host the way Trigger's page does and uses Trigger's note client, so the same page can later run under the host without JUCE.
- The page-side script that makes calls possible in a JUCE browser is shared with the plugins instead of copied.
- The pad page is split into an engine side and components, and a check keeps components from importing the engine side.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `groovebox-pad-screen`: the requirement on messages between a screen and the groovebox changes from one-way messages to answered calls and events, and gains the ending of notes held by a quiet screen.

## Impact

- `src/groovebox/GrooveboxScreen.{h,cpp}`, `GrooveboxPadsWindow.cpp`, `tests/cpp/GrooveboxTest.cpp`
- New `src/juce-web/NativeFunctionBootstrap.h`; `src/juce-plugin/InstrumentHostWebBridge.{h,cpp}` uses it; `tests/js/NativeFunctionBootstrapTest.mjs`
- `web/groovebox` (page, tests, built `dist/`, README); it now imports `web/trigger/engine/native-transport.mjs` and `web/tb303/src/note-audition.mjs`
- Not included: turning knobs, choosing patterns or editing steps from a screen; moving the groovebox app off JUCE; the numbered request envelope of the host without JUCE, which JUCE's own call mechanism replaces here.
