## 1. Prove the risky parts

- [ ] 1.1 [frontier] Measure whether a web view that is never shown keeps time: a script in it answers a message every 50 ms for two minutes with no window visible, on Linux. Done when the longest gap is recorded, and the design says which runs the script, the hidden web view or a Node process, with that figure as the reason.
- [ ] 1.2 [frontier] Serve a page and a script in TypeScript from a folder outside the repository with React and the studio API resolved from the host's installation and no `package.json` in the folder. Done when a saved change shows in a web view without a build, and a test does this from a temporary folder.

## 2. The scheduler

- [ ] 2.1 [frontier] The transport and the sorted list of notes on tracks in Rust, tests first. Done when the scenarios of "A transport in beats" and "Scheduled notes start on their frame" pass with exact frames at every block size named.
- [ ] 2.2 [standard] Control changes. Done when the scenarios of "Scheduled control changes happen on their frame" pass with measured output before and after the frame.
- [ ] 2.3 [frontier] Handing events over from another thread, late events and a full list. Done when the scenarios of "Late and refused events are reported" pass and a test shows that playing neither allocates nor locks.

## 3. The host

- [ ] 3.1 [standard] `studio.yaml`: reading, checking and refusing it. Done when "A mistake in studio.yaml" passes for a missing file, an unknown key and a value out of range, each named.
- [ ] 3.2 [frontier] The host app: tracks of Patch Player mixed to the output, the scheduler before them, the fade after them, MIDI to the live track. Done when "Opening a studio", the Stop scenarios with measured levels, and "A key on a MIDI keyboard" pass on a test device.
- [ ] 3.3 [standard] Windows from `studio.yaml`, the device calls, and the loopback-only server. Done when the scenarios of "Windows are views", "Devices are the host's" and "A studio reaches only its own API" pass, the refusals by fault injection.
- [ ] 3.5 [frontier] `dandrum-studio render`: the studio played with no device, with sound, figures and events written. Done when the scenarios of "A studio is rendered without a sound card" pass, with two renders compared sample for sample.
- [ ] 3.6 [standard] The log, the check for what is missing, and versions in `studio.yaml` and the API. Done when the scenarios of "The host keeps a log in the studio", "The host says what is missing" and "A studio from a later host" pass.
- [ ] 3.7 [frontier] Realtime bindings in `studio.yaml` as sources, shaping, targets and when, run on the audio path, each part tested alone and in a chain. Done when the scenarios of "Realtime bindings are built from parts" and "A binding that cannot work is refused" pass with the script stalled and no window open, and "A page shows the host's value" passes.
- [ ] 3.4 [standard] `./demo studio -- <folder>`, with `scripts/demos.json`, the launcher tests and the README. Done when the three demo-launcher checks pass.

## 4. The script

- [ ] 4.1 [frontier] Running the script where 1.1 decided, with its hooks and the look-ahead. Done when the scenarios of "A script is a set of hooks" and "The host keeps events ahead of the playhead" pass, including the slow scripts.
- [ ] 4.2 [standard] Published state and page messages, with a React hook for each. Done when the scenarios of "State goes to pages and messages come back" pass in a real web view.
- [ ] 4.3 [standard] Reload on save for the script, pages and patches, and mistakes shown. Done when the scenarios of "A saved file takes effect while the studio plays" pass, with no event lost or doubled across a script reload.
- [ ] 4.5 [standard] Data files and the changed-data hook. Done when the scenarios of "A studio keeps its data in files" pass, with an interrupted write leaving the old file.
- [ ] 4.6 [standard] MIDI out from the script, at once and at a beat. Done when the scenarios of "The script sends MIDI" pass on a test output with exact frames.
- [ ] 4.4 [standard] The worked examples: steps, loop, swing, a song order and controller lights, each a file with a test. Done when the scenarios of "Worked examples an agent builds from" pass, the last by fault injection.

## 5. Git

- [ ] 5.1 [standard] Save, versions and restore through the `git` program, from the host and as calls for pages. Done when the scenarios of "Git is the save" pass in a temporary studio, including a computer without git, and a test shows no remote is ever touched.
- [ ] 5.2 [frontier] Snapshots before and after every applied change, kept for good, with saves listed apart from the timeline. Done when the scenarios of "A snapshot before and after every change" pass and a test shows no commit is ever rewritten or dropped.

## 6. The starter

- [ ] 6.1 [standard] `./scaffold new studio` and its refusals. Done when the scenarios of "Scaffolding a studio" pass.
- [ ] 6.2 [standard] The synth-with-delay patch, the test phrase and the diagnostics page, all in the starter's folder. Done when the scenarios of "The starter studio is a diagnostics window" pass, with the echo measured.
- [ ] 6.3 [standard] Deleting the example. Done when both scenarios of "The starter's example is removed by deleting its folder" pass.

## 7. Telling agents

- [ ] 7.1 [frontier] The guide the scaffold writes into a studio (`AGENTS.md` and skills): the folder, the hooks, the worked examples, best practices, checking with the render and the log, saving. Done when "Built by prompting" passes with a fresh agent that has only a new studio's folder, every gap it hits is fixed in the guide or the host, and the scenarios of "A studio carries its own guide" pass.
- [ ] 7.3 [standard] A set-up skill in Dandrum that runs the check, installs what is missing when asked, and ends with a new studio playing its test sound. Done when a fresh agent follows it on a machine state with Node hidden from the path and reports the missing part and its fix.
- [ ] 7.2 [standard] Map every scenario in `spec-tests.map`, run the full suite, and get an independent review.
