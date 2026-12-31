# Dandrum Starter Instrument

The instrument a new product starts from: a sine wave with an envelope, and five controls. Its test works out each
sample without the engine and compares.

```bash
./demo starter-instrument
```

| File | What it is |
|---|---|
| `patch.yaml` | The sound. Each `control` input under `ports` is a knob in the plugin and a parameter in a host. |
| `product.cmake` | The product's title, kind and plugin code. `cmake/DandrumProduct.cmake` turns it into the plugin. |
| `tests/HostTest.cpp` | Loads the built plugin as a host does and checks its sound, parameters and saved state. |

Note 60 sounds at 220 Hz: a voice's note is a ratio of 1 at note 60 and an oscillator's pitch is a ratio of 220 Hz.
