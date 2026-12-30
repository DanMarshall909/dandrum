## 1. Controller facts

- [ ] 1.1 [standard] Record every control in the design's table on the owner's DDJ-SX2, both sides, and try the lights, pad colours and a message that selects Velocity Sampler mode. Done when the recording is a test fixture and the design states each result.

## 2. Core (Rust)

- [ ] 2.1 [standard] Track kinds, modes, scale, note colours and project format, tests first. Done when the tests for modes, pads, colours and files pass, including the owner's two saved songs opening unchanged.
- [ ] 2.2 [frontier] Input sources with their own track, held keys and recording. Done when the tests for both hands at once, a keyboard alone and held keys pass, and the existing sequencer tests pass unchanged.
- [ ] 2.3 [standard] The DDJ-SX2 table, strength, sensitivity, faders, and pick-up for knobs and faders. Done when the recorded fixture gives the expected actions and unused controls give none.
- [ ] 2.4 [standard] Note Repeat and Erase. Done when their scenarios pass, with no note left sounding for any order of releases.
- [ ] 2.5 [standard] Steps mode and the choice of drum sound. Done when their scenarios pass, including short tracks and undo.
- [ ] 2.6 [standard] The strip and the cursor. Done when their scenarios pass, including fast turns, both directions and a loop whose length is not a multiple of 16.
- [ ] 2.7 [standard] Capture. Done when its scenarios pass, with quantise on and off, swing, and tracks of different lengths.

## 3. App (JUCE)

- [ ] 3.1 [standard] Recognise the DDJ-SX2, also when plugged in later, and pass each device's source to the core. Done when an app test with virtual MIDI ports plays drums from one and a synth from the other.
- [ ] 3.2 [frontier] Keep and Go Back with plugin state while playing. Done when its scenarios pass with a CLAP and a VST3 plugin and the longest gap in the sound is measured and written in the design.
- [ ] 3.3 [standard] Lights, with track levels, note colours, the steps and the running light. Done when an app test reads the messages sent to a virtual port in each mode, including those on closing.
- [ ] 3.4 [standard] LOAD: the list, plugins and patches, and exchanging the instrument while playing. First show that a Patch Player opens a patch from a state the app wrote. Done when its scenarios pass with a real patch and the other tracks have no gap in a rendered loop.
- [ ] 3.5 [standard] The panel: modes, chosen drum sound, pads, Repeat, Erase, Capture, Keep, Go Back, drum steps, scale and sensitivity. Done when app tests click them, and pictures at the smallest and normal size show nothing cut off.

## 4. Sounds and documentation

- [ ] 4.1 [standard] A drum kit patch for the Patch Player with a sound on each of notes 36 to 51, from the existing 808 and 909 patches. Done when a render test finds sound on all 16 notes.
- [ ] 4.2 [mechanical] README: the modes and the DDJ-SX2 layout. Done when each control in it matches the core's table.

## 5. Verification

- [ ] 5.1 [mechanical] Sync the specs and map each scenario. Done when `scripts/check-spec-coverage` and `openspec validate add-groovebox-pads` pass.
- [ ] 5.2 [standard] Full Rust and app tests, clippy, build and CTest. Done when only failures that were there before remain, and they are named.
- [ ] 5.3 [frontier] Independent completion review with PASS on the exact commit, then push.
- [ ] 5.4 The owner makes a beat, by hitting pads and by steps, and a bass line on the DDJ-SX2 and keyboard without the mouse. This shows feel and delay, which tests cannot. Done when their remarks are recorded.
