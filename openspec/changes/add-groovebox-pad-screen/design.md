## Context

The groovebox panel is hand-written JUCE C++ compiled with `JUCE_WEB_BROWSER=0`. The TB-303 and sampler plugins already embed React pages through `juce::WebBrowserComponent` with the built page checked in under `web/<name>/dist` and linked as binary data. Notes from the on-screen keyboard go to `juce::MidiKeyboardState` in `GrooveboxDevices`, which queues them for the engine as MIDI input for the selected track; that is why they are heard and recorded.

The owner wants the platform's screen edge open: "i don't realy want to tie it to react". React is this screen's choice, not the contract.

## Goals / Non-Goals

**Goals:**
- Pads that play and record drums on the selected track.
- A message contract small enough to state in a few lines, with all rules about it on the C++ side.
- Logic that can be tested without a browser, on both sides.

**Non-Goals:**
- Controller pads, pattern-following lights, patch-provided drum names, other modes.
- Sample-accurate timing from the screen. A pad press crosses the browser and the message thread, as a click on the existing keyboard does.
- Replacing the C++ panel.

## Decisions

- **The messages are the contract.** State, groovebox to screen: `{ "groovebox": 1, "track": 1, "playing": false, "recording": false }`, tracks counted from 1. Note, screen to groovebox: `{ "note": 36, "velocity": 100, "on": true }`. A pure C++ unit, `GrooveboxScreen`, turns a `View` into the state text and a message text into an optional note. It has no browser in it, so the test target (which has no browser) covers it. Alternative: reuse `InstrumentHostWebBridge`; rejected because it is the plugin's parameter bridge, 38 functions about a different thing.
- **Notes go through `MidiKeyboardState`.** The pad window calls `noteOn`/`noteOff` on the same state object as the keyboard, so hearing, recording, track choice and note-off on stop behave as they already do and need no engine change. Channel 1, as the keyboard uses.
- **Pad layout, bank, velocity and keys live in the page** as a plain module (`pads.mjs`) tested with `node --test`, as `web/sampler` does. The groovebox does not know there are 16 pads; a different screen may lay out notes however it likes.
- **Velocity follows the app's keyboard**: lower on the pad is louder, 1 at the top edge to 127 at the bottom.
- **A separate window**, opened by a Pads button in the panel, not a region of the panel. The panel's layout is fixed-size hand-written code and the keyboard strip is too short for a 4 by 4 grid. A window can also sit on a second or touch screen.
- **Held notes end when the window loses the pointer or closes**, so a pad cannot stick.
- **Without a browser** the button is not created. `DANDRUM_NATIVE_ONLY` builds keep working.
- **The built page is checked in** (`web/groovebox/dist`), as for the other pages, so a C++ build needs no npm for this package.

## Risks / Trade-offs

- The app gains JUCE's browser helper on Linux, as the plugins have. → It is created only when the Pads window first opens.
- Latency of a click through a browser is higher than a controller pad. → Stated as a non-goal; controller pads are the plan for tight timing.
- The page cannot be exercised inside the real window by an automated test here. → The contract and the built page are tested separately; one manual check confirmed that the window shows the page, receives the state and stores a pad's note on a step. Nobody listened to it.
