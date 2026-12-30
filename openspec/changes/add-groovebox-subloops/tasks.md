## 1. The model

- [ ] 1.1 [frontier] Hold parts as subloops in fixed pools, with every part one cell. Done when all existing sequencer, project and app tests pass unchanged, and the owner's two saved songs open and save to the same bytes.
- [ ] 1.2 [frontier] Rows, nesting and playback through them, tests first. Done when the scenarios of "Parts are made of subloops" pass, with exact frames for a nested part, and a test shows that playing does not allocate.
- [ ] 1.3 [standard] Parts of up to 64 bars and time signatures in quarter and eighth notes with groups. Done when the "Loop patterns of steps" and "Time signatures" scenarios pass, including swing in 7/8 and a focus that snaps to eighth notes.

## 2. The focus

- [ ] 2.1 [standard] The focus in the sequencer: looping, shorter parts inside it, changes while playing. Done when its scenarios pass and no test leaves a note sounding after a change of focus.
- [ ] 2.2 [standard] Setting it: dials, widening, the whole and back, and the length of a new part. Done when their scenarios pass.

## 3. Changing the structure

- [ ] 3.1 [frontier] Repeat, Only here and Double, with undo. Done when their scenarios pass, including a focus that does not line up, a part that must first reach the end of the pattern, and full pools.
- [ ] 3.2 [standard] Recording, Capture, Erase and step editing inside rows. Done when a note recorded into one repeat is heard in every repeat, for nested rows too.

## 4. Pitch

- [ ] 4.1 [standard] Shift of a slot. Done when its scenarios pass in a major and a minor scale, with notes outside the scale.
- [ ] 4.2 [standard] Shapes, slot chords and held keys. Done when their scenarios pass and a change of chord never leaves a note sounding.

## 5. Files

- [ ] 5.1 [standard] Subloops, time signature and focus in project files, and refusing bad ones. Done when the file scenarios pass and each refusal names the subloop.
- [ ] 5.2 [mechanical] README: subloops, the focus, the three actions and the file format, with one example file that a test opens.

## 6. App

- [ ] 6.1 [standard] The panel: the outline of a part, the focus, Repeat, Only here, Double, shapes and the time signature. Done when app tests use each, and pictures at the smallest and normal size show nothing cut off.
- [ ] 6.2 [standard] The DDJ-SX2: wheels, the new buttons, slot colours and slot shift. Done when a recorded fixture gives the expected actions and an app test reads the lights of a row.

## 7. Verification

- [ ] 7.1 [mechanical] Sync the specs and map each scenario. Done when `scripts/check-spec-coverage` and `openspec validate add-groovebox-subloops` pass.
- [ ] 7.2 [standard] Full Rust and app tests, clippy, build and CTest. Done when only failures that were there before remain, and they are named.
- [ ] 7.3 [frontier] Independent completion review with PASS on the exact commit, then push.
- [ ] 7.4 The owner builds a track of several parts by hand: a groove with a fill, a bass figure under chords, and a refined passage. This shows whether the structure can be felt without the screen. Done when their remarks are recorded.
