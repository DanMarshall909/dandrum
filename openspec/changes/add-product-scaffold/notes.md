# Notes

## 2026-12-31: a throwaway instrument and effect, end to end (task 3.5)

Run from the repository root with Node 22 and `/usr/bin` first on `PATH`, on commit `43360f40`.

| Command | Result |
|---|---|
| `./scaffold new instrument throwaway-keys` | Created 5 files in `products/throwaway-keys`, changed the 3 shared files. |
| `./scaffold new effect throwaway-tape` | The same for `products/throwaway-tape`. Derived plugin codes `Dtke` and `Dtta`. |
| `cmake -S . -B build`, then build the two host tests, the two standalones and `dandrum-products-told-apart-test` | Exit 0. |
| `ctest --test-dir build -R 'product\|demo-launcher-inventory'` | 8 of 8 passed: `product-throwaway-keys-vst3`, `product-throwaway-tape-vst3` and `products-told-apart` among them. |
| `./demo throwaway-keys` and `./demo throwaway-tape` on a virtual display | Each built and was still running when stopped after 20 seconds. Nobody listened. |
| Remove both folders and restore the 3 shared files | `./scaffold check`: 3 products current. |

The `scaffold` check failed while the throwaway products existed: one test searched the whole README for the default
description of a new instrument, which the throwaway product also carried. The assertion now names its own product.

## 2026-12-31: a browser-free build (task 2.4)

`cmake -S . -B build/native-only-products -DDANDRUM_NATIVE_ONLY=ON`, building the host tests of `filter` and
`starter-instrument` and the Patch Player test: exit 0, and `ctest -R 'product-.*-vst3|^patch-player$'` passed 3 of 3.
The build folder (1.3 GiB) was removed afterwards.
