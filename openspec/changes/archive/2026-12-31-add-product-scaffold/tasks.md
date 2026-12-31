# Tasks

## 1. Characterise what the build function will reuse

- [x] 1.1 [standard] Confirm with the coverage report that `src/patch-player` and `src/juce-web` behaviour used by products (patch load from memory, knob binding, state save, note lease) is covered; add characterising tests for any gap and verify `ctest -R 'patch-player|groovebox'` passes
- [x] 1.2 [standard] Add a way for the Patch Player processor to start from an embedded patch with no file chooser, behind a test in `tests/cpp/PatchPlayerTest.cpp` that asserts a known rendered waveform; verify the existing Patch Player tests still pass unchanged

## 2. The build function and the plugin kinds

- [x] 2.1 [frontier] Write `cmake/DandrumProduct.cmake` with `dandrum_add_product` for `effect` and `instrument`, and a hand-written `products/filter` (the patch of `spikes/filter-ui`) using it; verify it builds, a host test loads its VST3 under its own title and plugin code, produces the signed stereo values the filter spike's own test asserts, is told apart from another Dandrum plugin, and that each invalid declaration is refused by name
- [x] 2.2 [standard] Add `products/starter-instrument` with a test that its output matches a known rendered waveform; verify the test fails for a wrong waveform, a wrong level and a renamed control, and passes for the product
- [x] 2.3 [standard] Add a check that every product's plugin is told apart from every other by a host, in place of naming one other plugin per product; verify it fails when two products share an identity
- [x] 2.4 [mechanical] Verify a `DANDRUM_NATIVE_ONLY` configure builds both products and passes their host tests, and record the command and result

## 3. The scaffold command for plugins

- [x] 3.1 [standard] Give each product a hand-owned `product.json` (name, kind, title, plugin code, patch, `scaffoldVersion`) and generate its `product.cmake` from it, marked as generated; write `./scaffold new instrument|effect <name>` and `scripts/scaffold.py` with templates made from the two existing products; verify tests cover creation of both kinds, the dry run, and the printed file list and launch command
- [x] 3.2 [standard] Add the refusals (bad name, name in use, plugin code in use, unknown kind, no place for its line in a shared file) and removal of partial output on failure; verify a test for each leaves the repository unchanged and that each message names the rule
- [x] 3.3 [standard] Register a new product in `products/products.cmake`, `scripts/demos.json` and `README.md`; verify the catalog guard passes after a scaffold and that a shared file with no place for the line is refused before anything is written
- [x] 3.4 [standard] Add the template check: `products/starter-instrument` and `products/starter-effect` equal what the templates render, byte for byte, and `./scaffold new effect filter` reproduces the declaration and generated files of `products/filter`; edit a template alone and verify the check names the first differing file
- [x] 3.5 [mechanical] Scaffold a throwaway instrument and effect, build them, run `./demo <name>` and their tests, then remove them; record the commands and results in the change's notes, and document `./scaffold new` in `README.md`

## 4. Screen bindings

- [x] 4.1 [frontier] Write `scripts/generate-screen-bindings.mjs` with declaration validation and the JavaScript emitters (`bindings.mjs`, `silent-bindings.mjs`); verify Node tests cover each refusal in the `screen-bindings` spec and that the stand-in refuses what the client refuses
- [x] 4.2 [frontier] Add the C++ emitter (`Bindings.h`) and the Rust and C emitters (`bindings.rs`, `bindings_abi.h`) with size and offset assertions and one implementation function per call in its own file; verify a round-trip test sends each type from a page-side call to a Rust implementation and back with exact values
- [x] 4.3 [standard] Add events: the fixed-size queue, the host's drain on its UI timer and the page subscription; verify a test raises an event in Rust and a subscribed page stand-in receives the exact payload, and that nothing in the path runs on the audio thread
- [x] 4.4 [standard] Declare Dandrum's own screen calls in `src/juce-web/screen-bindings.json`, generate them, and use them in the starter products; verify notes, the note lease and control values work from a starter page and that redefining a built-in name is refused
- [x] 4.5 [mechanical] Document the declaration format in `docs/` and verify its example generates

## 5. The starter page and the stale-page guard

- [x] 5.1 [standard] Build the starter React page (title, a note control, connection state, silent-preview notice) on the generated client, with page tests; verify `npm test` passes and the page opens in a browser as a labelled silent preview
- [x] 5.2 [standard] Add the shared embedded-page server and the generic-editor fallback to the build function's `SCREEN` argument; verify a product with a screen shows it, and that a `DANDRUM_NATIVE_ONLY` configure builds it with the generic controls
- [x] 5.3 [standard] Add the content-hash guard for built page files, covering product pages and `web/groovebox`; inject a source change without a rebuild and verify the check names the page and the rebuild command

## 6. The app kind

- [x] 6.1 [frontier] Add the `app` kind: a Dandrum-owned main that opens devices, plays the patch and shows the page; verify a headless test starts it, plays a note and stops it
- [x] 6.2 [standard] Add `./scaffold new app <name>` and `products/starter-app` as its reference product; verify the template check covers it

## 7. Regenerating and adding

- [x] 7.1 [standard] Add `./scaffold regenerate <name>|--all` and `./scaffold check`, make creation use the same path for generated files, and add `scaffold check` to CTest; verify tests cover a title change reaching every generated file and registration, a second run changing nothing, a hand-owned file in the way being refused, and an injected hand edit naming the file and the regenerate command
- [x] 7.2 [standard] Refuse a product recorded with a newer `scaffoldVersion`; verify tests cover an older product being regenerated to the current version and a newer one being refused with both versions stated
- [x] 7.3 [standard] Add `./scaffold add call` and `add event`, with one implementation file and one failing test per call; verify tests cover the declaration and generated files changing, an existing implementation file staying byte-for-byte unchanged, and a repeated name being refused
- [x] 7.4 [standard] Add `./scaffold add control`, `add screen` and `add core`, and draw the starter page's controls from the generated product details; verify tests cover a control reaching the host as a parameter and the page without a source change, an unknown port being refused with the patch's ports listed, and a screen added to a product created without one
- [x] 7.5 [standard] Rebuild the filter with the scaffold: `./scaffold new effect filter` and `add control` for its seven controls into a temporary tree; verify the generated files equal those of `products/filter` byte for byte and record the commands
- [x] 7.6 [mechanical] Measure the default build time before and after the reference products in one run and record both figures in the change's notes

## 8. Skill, rules and spec coverage

- [x] 8.1 [mechanical] Write the `dandrum-new-product` skill, update `dandrum-instrument` and add the product rule to `AGENTS.md`; verify a fresh agent given only the skill scaffolds, builds and launches a product without other guidance
- [x] 8.2 [mechanical] Map every scenario of `product-scaffold` and `screen-bindings` to a test in `spec-tests.map`; verify `scripts/check-spec-coverage` passes with no `todo` for these scenarios

## 9. Integration

- [x] 9.1 [standard] Run the full `ctest --test-dir build`, the page tests and `openspec validate add-product-scaffold`; verify all pass, or record each failure that predates this change with its cause
- [x] 9.2 [frontier] Get an independent completion review of the exact candidate and resolve its findings; verify the recorded verdict is PASS before pushing

## Workflow follow-up

- Sync the delta specs into `openspec/specs/` and archive the change after the review passes.
- Update the tracking issue with the commits, commands and results.
