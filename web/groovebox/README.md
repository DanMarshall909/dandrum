# Groovebox pad screen

The drum pads of Dandrum Groovebox: a React page shown in the app's `Pads` window.

```bash
npm ci
npm test          # the pad rules, the messages and the built page, without a browser
npm run dev       # a silent preview in a browser, also `./demo groovebox-pads`
npm run build     # writes dist/, which is checked in and built into the app
```

After changing the page, run `npm run build` and commit `dist/` with it: the app and the page test use `dist/`.
`ctest` runs these tests without `npm ci` here, taking jsdom from `web/sampler`, which the build already needs.

## The screen messages

A screen sees and commands the groovebox only through these messages. Each is JSON text. Nothing here is particular
to React: any page shown by the groovebox can use them. `src/groovebox/GrooveboxScreen.h` is the groovebox's side and
checks every message; `src/pads.mjs` and `src/host.mjs` are this page's side.

| Name | Direction | Text |
| --- | --- | --- |
| `grooveboxReady` | screen to groovebox | empty; asks for the state |
| `grooveboxState` | groovebox to screen | `{"groovebox":1,"track":1,"playing":false,"recording":false}` |
| `grooveboxNote` | screen to groovebox | `{"note":36,"velocity":100,"on":true}` |

- `groovebox` is the version of the messages. A screen ignores a state with a version it does not know.
- `track` is the selected track, counted from 1. The state is sent when it changes and when the screen says it is ready.
- A note plays on the selected track, as a key of the on-screen keyboard does, so it is heard and can be recorded.
  `note` is 0 to 127. `velocity` is 1 to 127 for a start. For an end it is not looked at and may be left out.
- The groovebox ignores a message it cannot read or whose values are out of range.

In the page the messages travel as events of `window.__JUCE__.backend`: `addEventListener(name, listener)` to receive
and `emitEvent(name, text)` to send.

Which notes the pads play, the banks, the loudness of a hit and the computer keys are this page's own business, in
`src/pads.mjs`. Keys are told apart by position (`KeyboardEvent.code`), so the letters on the pads are those of a US
keyboard. The groovebox does not know there are 16 pads.
