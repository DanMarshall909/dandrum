# Groovebox pad screen

The drum pads of Dandrum Groovebox: a React page shown in the app's `Pads` window.

```bash
npm ci
npm test          # the pad rules, the engine side, the contract and the built page, without a browser
npm run dev       # a silent preview in a browser, also `./demo groovebox-pads`
npm run build     # writes dist/, which is checked in and built into the app
```

After changing the page, run `npm run build` and commit `dist/` with it: the app and the page test use `dist/`.
`ctest` runs these tests without `npm ci` here, taking jsdom from `web/sampler`, which the build already needs.

## The screen contract

A screen sees and commands the groovebox only through named calls, each answered, and one named event. They are the
calls Trigger's screens make to a JUCE host, so one page-side contract serves both. Nothing here is particular to
React. `src/groovebox/GrooveboxScreen.h` is the groovebox's side and checks every call; `src/engine/` is this page's.

| Name | Kind | Arguments or value | Answer |
| --- | --- | --- | --- |
| `noteOn` | call | `note` 0 to 127, `velocity` above 0 and up to 1 | nothing |
| `noteOff` | call | `note` | nothing |
| `noteHeartbeat` | call | none | nothing |
| `getGrooveboxState` | call | none | the state |
| `grooveboxStateChanged` | event | the state | |

- The state is `{"groovebox":1,"track":1,"playing":false,"recording":false}`. `groovebox` is the version; a screen
  ignores a state with a version it does not know. `track` is the selected track, counted from 1. A screen calls for
  the state when it loads and is sent the event whenever it changes.
- A note plays on the selected track, as a key of the on-screen keyboard does, so it is heard and can be recorded.
- A refused call is answered with a string saying what was wrong, and nothing sounds. An extra argument to `noteOn`
  or `noteOff` is refused: Trigger's hosts take a generation there, and the groovebox has none.
- `noteOn` is refused while that note is already down on the on-screen keyboard, so a screen cannot take over a held
  key and then end it. This is all the groovebox can tell: a note held on a MIDI controller is not seen, and is struck
  again and ended by the screen; and a key pressed on a note a screen already holds shares its fate with the screen's.
- The groovebox ends every note a screen holds when it has heard no note call and no heartbeat from it for 2 seconds,
  and when the screen closes. A screen holding a note sends `noteHeartbeat` each second.

A page finds its host with `selectNativeTransport` from `web/trigger/engine/native-transport.mjs`: `window.__DANDRUM__`
(the host without JUCE), else `window.__JUCE__.backend`, else none, which is the silent preview. Either gives a
`backend` with `getNativeFunction(name)(...args)`, a promise of the answer, and `addEventListener(event, listener)`.
In the app the groovebox adds `getNativeFunction` with the script in `src/juce-web/NativeFunctionBootstrap.h`, which the
plugins use too. Notes go out through `createNoteAudition` from `web/tb303/src/note-audition.mjs`, as Trigger's do.

## The page

- `src/engine/`: the contract's names, the host selection, the engine that speaks to a host, and a silent one of the
  same shape for the browser preview.
- `src/components/`: React. A component receives values and callbacks and never imports from `engine/`;
  `tests/components.test.mjs` fails if one does.
- `src/main.tsx` joins the two. `src/pads.mjs` holds the pad rules.

Which notes the pads play, the banks, the loudness of a hit and the computer keys are this page's own business, in
`src/pads.mjs`. Keys are told apart by position (`KeyboardEvent.code`), so the letters on the pads are those of a US
keyboard. The groovebox does not know there are 16 pads.
