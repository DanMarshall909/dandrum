## Context

Trigger's page never touches a browser bridge directly. It asks `selectNativeTransport(window)` for a `backend` with `getNativeFunction(name)(...args)` returning a promise, and `addEventListener(event, listener)`. Two hosts provide that backend: JUCE plugins (`window.__JUCE__.backend`, with a small page-side script adding `getNativeFunction`) and the host without JUCE (`window.__DANDRUM__`, whose backend wraps the numbered request and reply envelope of `trigger-host/src/protocol.rs`). Under JUCE a call is answered with nothing for success or a string saying what was wrong (`InstrumentHostWebBridge::noteOnFromWeb`); `native-engine.mjs` turns a string into an error. Notes are `noteOn(note, normalisedVelocity[, generation])`, `noteOff(note[, generation])`, `noteHeartbeat()`, and the host ends a screen's notes after 2000 ms of silence.

The groovebox is a JUCE app, so its place in this architecture is the JUCE host's.

## Goals / Non-Goals

**Goals:** one screen contract in the repository; the pad page reuses Trigger's host selection and note client; calls are answered; a quiet screen cannot leave a note sounding.

**Non-Goals:** new screen abilities; the numbered envelope (JUCE correlates calls itself, as it does for the plugins); moving the groovebox to the host without JUCE.

## Decisions

- **Calls and their answers.** `noteOn(note, velocity)`: `note` a whole number 0 to 127, `velocity` above 0 and up to 1. `noteOff(note)`. `noteHeartbeat()`. `getGrooveboxState()` answers with the state object. A refused call is answered with a string; an accepted note call with nothing. These are the plugin bridge's names, argument order and reply convention.
- **No generation argument.** Trigger's third argument ties a note to a revision of the instrument's document, so that a note for a replaced instrument is refused. The groovebox has no such revisions; a note plays the selected track whatever it is. An extra argument to `noteOn` or `noteOff` is refused, not ignored, so that adding generations later cannot be silently misread. Trigger's hosts also refuse `noteOff` for a note another editor holds; the groovebox answers it with nothing and ends nothing. These are the deviations from Trigger's note calls.
- **A note down on the on-screen keyboard is refused.** Trigger's hosts record an owner for each note and refuse a second editor with "This note is held by another editor session". The groovebox plays through JUCE's keyboard state, which knows only that a note is down. So `noteOn` is refused when the note is down and this screen did not start it; otherwise the screen's release would end the other holder's note. Known limits, which need an owner for each note in the sequencer to remove: (1) a key, on the on-screen keyboard or a controller, pressed on a note a pad already holds strikes it again; the key's release then ends the pad's note, and the pad's release, lease or closing ends the key's, including a later press of that key while the pad is still held. (2) Notes from a MIDI controller do not pass through the keyboard state, so a pad on a pitch held on a controller is accepted, strikes the note again and ends it on release.
- **State as an event with a payload.** `grooveboxStateChanged` carries the state object (`groovebox` version, `track`, `playing`, `recording`), as `parameterStateChanged` carries its state. A page asks once with `getGrooveboxState` when it loads; that replaces `grooveboxReady`.
- **Note session in C++ without a browser.** `screen::NoteSession` holds which notes this screen started, the time of its last note or heartbeat, and answers a call given a name, arguments and the time. The window only forwards. So the tests need no browser, and closing the window ends this screen's notes and not ones the on-screen keyboard holds.
- **One page-side call script.** The generic part of the plugins' script moves to `src/juce-web/NativeFunctionBootstrap.h`. The plugin bridge adds its parameter-state acknowledgement on top. Alternative: copy the 15 lines into the groovebox. Refused: it is the kind of copy that drifts.
- **Shared page code by import.** `web/groovebox` imports `selectNativeTransport` from `web/trigger/engine/` and `createNoteAudition` from `web/tb303/src/`, where Trigger imports it from too. Moving both to `web/shared` would be tidier and touches Trigger's guards; left for when a third user appears.
- **Engine side and components.** `src/engine/` holds the host selection, the real engine and a silent one behind one shape (`noteOn`, `noteOff`, `releaseAll`, `onState`, `silent`, `close`); `src/components/` holds React. A test fails if a component imports from `engine/`, as Trigger's `check-components` does.

## Risks / Trade-offs

- The plugin bridge's script changes shape → its existing test (`native-function-bootstrap`) runs against the composed script unchanged in what it asserts.
- A page stalled for more than 2 seconds loses its held notes → that is the purpose; the page's own record may then show a pad lit until it is released.
- A second hit on a pad can be lost when its release and the new press both fall inside one call's round trip, because the shared note client sends the latest wanted state for each pitch and not every change. Trigger behaves the same. A round trip is far shorter than a hand, so this needs a stalled app; if it shows on drum pads, the fix belongs in the shared client.
- `web/groovebox` now depends on files in two other packages → the page test and the contract test fail if either moves.
