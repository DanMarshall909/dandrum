# Dandrum Filter

A stereo filter effect: a high-pass, a bell and a low-pass in a row, with seven controls. It is the filter of
`spikes/filter-ui` rebuilt as a product, and its tests assert the output values that spike's own test asserts.

```bash
./demo filter
```

| File | What it is |
|---|---|
| `patch.yaml` | The sound. Each `control` input under `ports` is a knob in the plugin and a parameter in a host. |
| `product.json` | The title, kind and plugin code. After changing it, run `./scaffold regenerate filter`. |
| `product.cmake` | Generated from `product.json`. Do not edit it. |
| `bindings.json` | The calls and events of your own that the product's screen has. Dandrum's own (notes, state, controls) are always there. |
| `generated/` | The screen bindings, generated from `bindings.json`. Do not edit them. |
| `screen/src/` | The product's page, in React, drawn from the seven controls `product.json` lists. `screen/tests/` are its tests. |
| `screen/dist/` | The page's built files, which the plugin shows. Build them again after changing the page. |
| `screen/index.html`, `screen/vite.config.mjs`, `screen/public/product.js` | Generated. Do not edit them. |
| `tests/HostTest.cpp` | Loads the built plugin as a host does and checks its sound, parameters and saved state. |

The product holds no plugin or window code. To change the sound, edit `patch.yaml` and build again. It was made with
the scaffold: `./scaffold new effect filter`, this patch in place of the starter's, and `./scaffold add control filter
<port>` for each of the seven ports; a test repeats those commands and compares the result with this folder.
