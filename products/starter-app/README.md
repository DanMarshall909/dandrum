# Dandrum Starter App

An app made with Dandrum: a program of its own that opens the audio and MIDI devices, plays `patch.yaml` and shows
its page as its window. It starts as a sine wave with an envelope; change `patch.yaml` to make it your own.

```bash
./demo starter-app
ctest --test-dir build -R 'product-starter-app'
```

| File | What it is |
|---|---|
| `patch.yaml` | The sound. Each `control` input under `ports` is a knob, and `./scaffold add control` puts one on the page. |
| `product.json` | The title and kind. After changing it, run `./scaffold regenerate starter-app`. |
| `product.cmake` | Generated from `product.json`. Do not edit it. |
| `bindings.json` | The calls and events of your own that the product's screen has. Dandrum's own (notes, state, controls) are always there. |
| `generated/` | The screen bindings, generated from `bindings.json`. Do not edit them. |
| `core/src/` | The app's own Rust: one file for each call in `core/src/calls/`. `./scaffold add call` starts one. |
| `screen/src/` | The app's page, in React. It is yours to redesign. `screen/tests/` are its tests. |
| `screen/dist/` | The page's built files, which the app shows. Build them again after changing the page. |
| `screen/index.html`, `screen/vite.config.mjs`, `screen/public/product.js` | Generated. Do not edit them. |
| `tests/AppTest.cpp` | Starts the app on a test device, plays a note from its screen and stops it. |

The product holds no window, device or main code: those are Dandrum's. A build without browser support shows
Dandrum's knobs in place of the page.

```bash
npm ci --prefix products/starter-app/screen          # once
npm run dev --prefix products/starter-app/screen     # the page in a browser: a silent preview, and it says so
npm test --prefix products/starter-app/screen
npm run build --prefix products/starter-app/screen   # after changing the page; the check page-builds-current fails until then
```

The test works out each sample of the starting sound without the engine and compares. When the sound changes, change
what the test expects with it. Note 60 sounds at 220 Hz: a voice's note is a ratio of 1 at note 60 and an oscillator's
pitch is a ratio of 220 Hz.
