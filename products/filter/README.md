# Dandrum Filter

A stereo filter effect: a high-pass, a bell and a low-pass in a row, with seven controls. It is the filter of
`spikes/filter-ui` rebuilt as a product, and its tests assert the output values that spike's own test asserts.

```bash
./demo filter
```

| File | What it is |
|---|---|
| `patch.yaml` | The sound. Each `control` input under `ports` is a knob in the plugin and a parameter in a host. |
| `product.cmake` | The product's title, kind and plugin code. `cmake/DandrumProduct.cmake` turns it into the plugin. |

The product holds no plugin or window code. To change the sound, edit `patch.yaml` and build again.
