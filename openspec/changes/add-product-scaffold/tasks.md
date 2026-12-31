# Tasks

## 1. Characterise what the build function will reuse

- [ ] 1.1 [standard] Confirm with the coverage report that `src/patch-player` and `src/juce-web` behaviour used by products (patch load from memory, knob binding, state save, note lease) is covered; add characterising tests for any gap and verify `ctest -R 'patch-player|groovebox'` passes
- [x] 1.2 [standard] Add a way for the Patch Player processor to start from an embedded patch with no file chooser, behind a test in `tests/cpp/PatchPlayerTest.cpp` that asserts a known rendered waveform; verify the existing Patch Player tests still pass unchanged

## 2. The build function and the three kinds

- [x] 2.1 [frontier] Write `cmake/DandrumProduct.cmake` with `dandrum_add_product` for `effect` and `instrument`, and a hand-written `products/filter` (the patch of `spikes/filter-ui`) using it; verify it builds, a host test loads its VST3 under its own title and plugin code, produces the signed stereo values the filter spike's own test asserts, is told apart from another Dandrum plugin, and that each invalid declaration is refused by name
- [ ] 2.2 [standard] Add `products/starter-instrument` with a test that its output matches a known rendered waveform and that two products scanned together are listed separately; verify it fails before the product exists and passes after
- [ ] 2.3 [frontier] Add the `app` kind: a Dandrum-owned main that opens devices, plays the patch and shows the page; verify a headless test starts it, plays a note and stops it
- [ ] 2.4 [standard] Add the shared embedded-page server and the generic-editor fallback; verify a `DANDRUM_NATIVE_ONLY` configure builds both starter plugins and a test finds the generic controls
- [ ] 2.5 [mechanical] Measure the default build time before and after the three starter products in one run and record both figures in the change's notes; document `dandrum_add_product` in `README.md` and verify each documented command runs as written

## 3. Screen bindings

- [ ] 3.1 [frontier] Write `scripts/generate-screen-bindings.mjs` with declaration validation and the JavaScript emitters (`bindings.mjs`, `silent-bindings.mjs`); verify Node tests cover each refusal in the `screen-bindings` spec and that the stand-in refuses what the client refuses
- [ ] 3.2 [frontier] Add the C++ emitter (`Bindings.h`) and the Rust and C emitters (`bindings.rs`, `bindings_abi.h`) with size and offset assertions and one implementation function per call in its own file; verify a round-trip test sends each type from a page-side call to a Rust implementation and back with exact values
- [ ] 3.3 [standard] Add events: the fixed-size queue, the host's drain on its UI timer and the page subscription; verify a test raises an event in Rust and a subscribed page stand-in receives the exact payload, and that nothing in the path runs on the audio thread
- [ ] 3.4 [standard] Declare Dandrum's own screen calls in `src/juce-web/screen-bindings.json`, generate them, and use them in the starter products; verify notes, the note lease and control values work from a starter page and that redefining a built-in name is refused
- [ ] 3.5 [mechanical] Add the `--check` mode to CTest for every declaration; inject a stale file and a hand edit and verify the diagnostic names the file and the regenerating command; document the declaration format in `docs/` and verify its example generates

## 4. The starter page and the stale-page guard

- [ ] 4.1 [standard] Build the starter React page (title, a note control, connection state, silent-preview notice) on the generated client, with page tests; verify `npm test` passes and the page opens in a browser as a labelled silent preview
- [ ] 4.2 [standard] Add the content-hash guard for built page files, covering product pages and `web/groovebox`; inject a source change without a rebuild and verify the check names the page and the rebuild command

## 5. The scaffold command

- [ ] 5.1 [standard] Split the hand-written starter products into hand-owned starter files and generated files with a `product.json` each, turn both into templates and write `./scaffold` and `scripts/scaffold.py`; verify tests cover creation of each kind, the dry run, and the printed file list and launch command
- [ ] 5.2 [standard] Add the refusals (bad name, name in use, plugin code in use, unknown kind, missing markers) and removal of partial output on failure; verify a test for each leaves the repository unchanged and that each message names the rule
- [ ] 5.3 [standard] Register products in `products/products.cmake`, `scripts/demos.json` and `README.md`, and teach `demo-launcher-inventory` about `products/`; inject an unregistered folder and a registration without a folder and verify each diagnostic names the fault
- [ ] 5.4 [standard] Add `./scaffold regenerate <name>|--all` and `./scaffold check`, make creation use the same path for generated files, and add `scaffold check` to CTest in place of the per-declaration check of 3.5; verify tests cover a title change reaching every generated file and registration, a second run changing nothing, a hand-owned file in the way being refused, and an injected hand edit naming the file and the regenerate command
- [ ] 5.5 [standard] Record `scaffoldVersion` in `product.json` on creation and regeneration, and refuse a product recorded with a newer version; verify tests cover an older product being regenerated to the current version and a newer one being refused with both versions stated
- [ ] 5.6 [standard] Add `./scaffold add call` and `add event`, with one implementation file and one failing test per call; verify tests cover the declaration and generated files changing, an existing implementation file staying byte-for-byte unchanged, and a repeated name being refused
- [ ] 5.7 [standard] Add `./scaffold add control`, `add screen` and `add core`, and draw the starter page's controls from the generated product details; verify tests cover a control reaching the host as a parameter and the page without a source change, an unknown port being refused with the patch's ports listed, and a screen added to a product created without one
- [ ] 5.8 [mechanical] Regenerate the three starter products from the templates and add the byte-for-byte template check; edit a template without regenerating and verify the check names the first differing file
- [ ] 5.9 [standard] Rebuild the filter with the scaffold: `./scaffold new effect filter` and `add control` for its seven controls into a temporary tree; verify the generated files equal those of `products/filter` byte for byte and record the commands
- [ ] 5.10 [mechanical] Scaffold a throwaway product of each kind, add a call, an event and a control to it, build it, run `./demo <name>` and its tests, then remove it; record the commands and results in the change's notes

## 6. Skill, rules and spec coverage

- [ ] 6.1 [mechanical] Write the `dandrum-new-product` skill, update `dandrum-instrument` and add the product rule to `AGENTS.md`; verify a fresh agent given only the skill scaffolds, builds and launches a product without other guidance
- [ ] 6.2 [mechanical] Map every scenario of `product-scaffold` and `screen-bindings` to a test in `spec-tests.map`; verify `scripts/check-spec-coverage` passes with no `todo` for these scenarios

## 7. Integration

- [ ] 7.1 [standard] Run the full `ctest --test-dir build`, the page tests and `openspec validate add-product-scaffold`; verify all pass, or record each failure that predates this change with its cause
- [ ] 7.2 [frontier] Get an independent completion review of the exact candidate and resolve its findings; verify the recorded verdict is PASS before pushing

## Workflow follow-up

- Sync the delta specs into `openspec/specs/` and archive the change after the review passes.
- Update the tracking issue with the commits, commands and results.
