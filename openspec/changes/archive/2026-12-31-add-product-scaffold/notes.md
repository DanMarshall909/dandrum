# Notes

## 2026-12-31: coverage of what products reuse (task 1.1)

There is no C++ coverage step in the build, so one was made for this check: a second build folder configured with
`-DDANDRUM_NATIVE_ONLY=ON -DCMAKE_CXX_FLAGS="--coverage -O0"`, building `dandrum-patch-player-test` and
`dandrum-groovebox-test`, then `gcov` over `src/`. The folder (1.5 GiB) was removed afterwards.

| File | Lines run by the tests, before | After the new tests |
|---|---|---|
| `src/patch-player/PatchPlayerProcessor.cpp` | 442 of 484 | 454 of 484 |
| `src/patch-player/LivePatch.cpp` | 251 of 259 | 251 of 259 |
| `src/patch-player/PatchBindings.cpp` | 30 of 33 | 30 of 33 |
| `src/groovebox/GrooveboxScreen.cpp` (the note lease) | 67 of 67 | 67 of 67 |

`src/juce-web` holds a constant and a script and has no lines to run. Loading a patch from memory, saving and
restoring state, and the note lease were covered. Four gaps were in behaviour a product has, and each now has a test
in `tests/cpp/PatchPlayerTest.cpp`:

- A control a saved project never saw takes the next free knob, not one in use.
- A patch with more controls than knobs leaves the rest at their port defaults.
- The name and the unknown tail length a host is told.
- A product whose patch does not load. This test found a fault: `prepareToPlay` read the latency of a patch that was
  not there and crashed the host. It now gives no latency, tries the product's own patch again, and the product is
  silent and says why.

What remains unrun is the file handling a product does not have (`reload` of a project that failed, `saveCopyAndOpen`),
one defensive refusal the engine makes first (`kernel.document.no_output`), and mixing branches for mono hosts.
`ctest --test-dir build -R 'patch-player|groovebox'`: 8 of 8 passed.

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
