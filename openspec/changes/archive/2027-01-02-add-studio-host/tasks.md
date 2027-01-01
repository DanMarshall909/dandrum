Begin only when `add-note-scheduler` is complete.

## 1. Prove the risky parts

- [x] 1.1 [frontier] Measure a web view that is never shown, on Linux: a script in it answers a message every 50 ms for two minutes, with no window, with a busy visible page, and with the message thread blocked for 200 ms. Done when the longest gaps are recorded and the design names what runs the script live, the hidden web view or a Node process, with those figures as the reason.
- [x] 1.2 [frontier] Serve a page and a script in TypeScript from a folder outside the repository, with React and the studio API resolved from `web/studio-runtime`, no `package.json` in the folder, Vite's cache outside it, and the API's types visible to an editor. Done when a test saves a change in a temporary folder and a web view shows it without a build, and the folder holds no file it did not start with.

## 2. A studio that plays

- [x] 2.1 [standard] `studio.yaml`: reading, checking, versions and refusals. Done when "A mistake in studio.yaml" and "A studio from a later host" pass, each refusal naming what would be accepted.
- [x] 2.2 [frontier] The host app: named tracks of Patch Player mixed to the output with levels, the scheduler before them, the fade and reset after them, MIDI to the live track. Done when "Opening a studio", the scenarios of "The transport and levels are asked for" with measured levels, and "A key on a MIDI keyboard" pass on a test device.
- [x] 2.3 [frontier] The script where 1.1 decided, its hooks, the look-ahead and the first span before Play. Done when the scenarios of "A script is a set of hooks" and "The host keeps events ahead of the playhead" pass.
- [x] 2.4 [standard] Taking answers back, and restarting a script that hangs. Done when the scenarios of "The script takes back what it answered" and "A script that hangs is restarted" pass.

## 3. A studio you can see and check

- [x] 3.1 [standard] Windows from `studio.yaml`, published state, requests, the device calls, and the server that answers only this computer. Done when the scenarios of "Windows are views", "State goes to pages and requests come back", "Devices are the host's" and "A studio stays in its folder" pass, the refusals by fault injection.
- [x] 3.2 [frontier] `dandrum-studio render` with no device or display, in lockstep with the script. Done when the scenarios of "A studio is rendered without a sound card" and "Copied to another place" pass, two renders compared sample for sample.
- [x] 3.3 [standard] The log and its size limit. Done when the scenarios of "The host keeps a log in the studio" pass.
- [x] 3.4 [standard] `./demo studio -- <folder>`, with `scripts/demos.json`, the launcher tests and the README. Done when the three demo-launcher checks pass.

## 4. Changing it while it plays

- [x] 4.1 [frontier] The host watches the folder and applies a saved patch, script, page or `studio.yaml`, batching saves. Done when the scenarios of "A saved file takes effect while the studio plays" pass with measured output and event lists.
- [x] 4.2 [frontier] Realtime bindings as sources, shaping, targets and when, each part tested alone and in a chain. Done when the scenarios of "Realtime bindings are built from parts" and "A binding that cannot work is refused" pass with the script stalled and no window open.
- [x] 4.3 [frontier] Script modules play live in Patch Player and as a binding's shaping; first characterise why they do not today. Done when the scenarios of "Engine scripts are realtime logic" pass, and the realtime-safety tests of Patch Player pass unchanged.

## 5. The starter and the guide

- [x] 5.1 [standard] `./scaffold new studio` and its refusals, with the modified product-scaffold scenarios. Done when the scenarios of "Scaffolding a product" and "Scaffolding a studio" pass.
- [x] 5.2 [standard] The synth-with-delay patch, the test phrase and the diagnostics page, all in the starter's folder, and deleting them. Done when the scenarios of "The starter studio is a diagnostics window", with the echo measured, and of "The starter's example is removed by deleting its folder" pass.
- [x] 5.3 [standard] Songs as folders, data files for a song and for the instrument, and the hooks for changed data and an opened song. Done when the scenarios of "Data is kept in files" pass, and those of "A studio holds songs" that need no history; the two restore scenarios pass with section 7.
- [x] 5.4 [standard] MIDI out from the script, at once and at a beat. Done when the scenarios of "The script sends MIDI" pass on a test output.
- [x] 5.5 [frontier] The guide the scaffold writes into a studio, with the worked examples as tested files. Done when the scenarios of "Worked examples an agent builds from", "The examples make a step sequencer" and "A studio carries its own guide" pass.
- [x] 5.6 [frontier] Acceptance run, not a test: a fresh agent given only a new studio's folder is asked for the step sequencer of "Done means". Done when it succeeds, and every gap it hit is fixed in the guide or the host and recorded on the issue.
  - Run on 2027-01-01. The agent built the sequencer with swing, a clap, a four-bar sweep and lights, and compiled nothing. There is no issue for this change, so its gaps are recorded here.
  - Fixed in the host: `./demo studio` did not find its target; no way to run without a build (`./demo --built`); a ramp on the same beat as a jump lost the jump; no way to see lights in a render (`--midi-output`).
  - Fixed in the guide and its example: pad layouts and colours of common controllers, a tempo field that sent every digit, the units and fields of a render's figures and events, what a binding does without a range, when `tsc` works, when to leave out `live`, mono patches, the title that the example replaces.
  - Left to the musician: how it sounds, and the knob, the page and the lights on real hardware. Nothing turns a knob or clicks a page in a render, and the guide says so.

## 6. The timeline

- [x] 6.1 [frontier] Snapshots on their own ref with their own index: on open, after each applied change and around the host's own changes. Done when the scenarios of "A timeline of every applied change" pass, and a test shows no snapshot is ever rewritten or dropped.

## 7. Versions

- [x] 7.1 [standard] Save as a tag, with the guide's section on saving, the list of versions, and bringing back a version, a snapshot or one file. Done when the scenarios of "A save marks a version" and "An earlier state is brought back" pass in a temporary studio, and a test shows no remote and no branch is ever touched.
- [x] 7.3 [frontier] What a snapshot holds, the large-file warning, and removing a path from all history. Done when the scenarios of "What a snapshot holds" and "A file is removed from all history" pass, the second compared file by file across every snapshot.
- [x] 7.2 [standard] `dandrum-studio changes`, saves with no message, and notes on a version. Done when the scenarios of "A save says what changed" pass.

## 8. Set-up

- [x] 8.1 [standard] `dandrum-studio check`, and a set-up skill in Dandrum that runs it, installs what is missing when asked, and ends with a new studio playing its test sound. Done when the scenarios of "The host says what is missing" pass and a fresh agent follows the skill with Node hidden from the path and reports the missing part and its fix.

## 9. Closing

- [x] 9.1 [standard] Map every scenario in `spec-tests.map`, run the full suite, and get an independent review.
