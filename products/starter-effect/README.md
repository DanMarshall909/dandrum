# Dandrum Starter Effect

An effect made with Dandrum. It starts as a level control; change `patch.yaml` to make it your own.

```bash
./demo starter-effect
ctest --test-dir build -R 'product-starter-effect'
```

| File | What it is |
|---|---|
| `patch.yaml` | The sound. Each `control` input under `ports` is a knob in the plugin and a parameter in a host. |
| `product.json` | The title, kind and plugin code. After changing it, run `./scaffold regenerate starter-effect`. |
| `product.cmake` | Generated from `product.json`. Do not edit it. |
| `bindings.json` | The calls and events of your own that the product's screen has. Dandrum's own (notes, state, controls) are always there. |
| `generated/` | The screen bindings, generated from `bindings.json`. Do not edit them. |
| `tests/HostTest.cpp` | Loads the built plugin as a host does and checks its sound, parameters and saved state. |

The test sends an impulse through the starting effect and expects it back at half its level. When the sound changes,
change what the test expects with it.
