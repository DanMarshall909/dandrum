# Dandrum Starter Instrument

An instrument made with Dandrum. It starts as a sine wave with an envelope and five controls; change `patch.yaml` to
make it your own.

```bash
./demo starter-instrument
ctest --test-dir build -R 'product-starter-instrument'
```

| File | What it is |
|---|---|
| `patch.yaml` | The sound. Each `control` input under `ports` is a knob in the plugin and a parameter in a host. |
| `product.json` | The title, kind and plugin code. After changing it, run `./scaffold regenerate starter-instrument`. |
| `product.cmake` | Generated from `product.json`. Do not edit it. |
| `bindings.json` | The calls and events of your own that the product's screen has. Dandrum's own (notes, state, controls) are always there. |
| `generated/` | The screen bindings, generated from `bindings.json`. Do not edit them. |
| `screen/src/` | The product's page, in React. It is yours to redesign. `screen/tests/` are its tests. |
| `screen/dist/` | The page's built files, which the plugin shows. Build them again after changing the page. |
| `screen/index.html`, `screen/vite.config.mjs`, `screen/public/product.js` | Generated. Do not edit them. |
| `tests/HostTest.cpp` | Loads the built plugin as a host does and checks its sound, parameters and saved state. |

The plugin shows the page in `screen/`. A build without browser support shows Dandrum's knobs in its place.

```bash
npm ci --prefix products/starter-instrument/screen          # once
npm run dev --prefix products/starter-instrument/screen     # the page in a browser: a silent preview, and it says so
npm test --prefix products/starter-instrument/screen
npm run build --prefix products/starter-instrument/screen   # after changing the page; the check page-builds-current fails until then
```

The test works out each sample of the starting sound without the engine and compares. When the sound changes, change
what the test expects with it. Note 60 sounds at 220 Hz: a voice's note is a ratio of 1 at note 60 and an oscillator's
pitch is a ratio of 220 Hz.
