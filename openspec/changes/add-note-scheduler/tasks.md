## 1. The scheduler

- [ ] 1.1 [frontier] The transport and the sorted list in Rust, tests first. Done when the scenarios of "A transport in beats" and "Scheduled notes start on their frame" pass with exact frames at every block size named.
- [ ] 1.2 [frontier] Handing notes over from another thread, late notes and a full list. Done when the scenarios of "Late and refused notes are reported" pass and a test shows that playing neither allocates nor locks.
- [ ] 1.3 [standard] The scheduler in the app host's audio callback, before the patch renders, and the half-second fade after it. Done when a C++ test plays a scheduled note through the starter patch and checks its first sample's frame, and the Stop scenarios pass with measured levels.

## 2. The screen

- [ ] 2.1 [standard] The built-in calls and the event, declared and generated. Done when the scenarios of "Screen calls for the transport" pass in the starter app's real web view, and `./scaffold check` passes for every product.
- [ ] 2.2 [standard] The look-ahead helper in the generated client. Done when its scenarios pass, including a page stalled for half a bar.
- [ ] 2.3 [standard] The device calls and events for an app's screen. Done when the scenarios of "An app's screen can see its devices" pass on a test device, including no device.
- [ ] 2.4 [standard] The synth-with-delay patch and the diagnostics page, in the template and the reference product together. Done when "The starter app is a diagnostics window" passes, with the echo measured, and the silent preview shows the same.
- [ ] 2.5 [standard] The example in its own folders. Done when both scenarios of "The starter's example is removed by deleting its folder" pass, the second by fault injection.

## 3. The dev page

- [ ] 3.1 [frontier] `--dev` in the app host and `./demo`. Done when the three scenarios of "An app shows its page from a dev server" pass, with the refusal tested by fault injection.

## 4. Telling agents

- [ ] 4.1 [mechanical] `docs/screen-bindings.md`, the product README template and the `dandrum-new-product` skill: the transport calls, the helper and `--dev`.
- [ ] 4.2 [standard] Map every scenario in `spec-tests.map`, run the full suite, and get an independent review.
