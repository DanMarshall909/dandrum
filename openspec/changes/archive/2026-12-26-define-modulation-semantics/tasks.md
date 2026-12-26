## 1. Inventory and reference capture

- [x] 1.1 List every built-in control input with its declared default, range, the clamp its DSP function applies, and where the function samples it (per sample, per block, at note or trigger start); record disagreements between declared range and DSP clamp in this change.
- [x] 1.2 Grep every checked-in patch, example and fixture for explicit `update_timing` on public parameters and for cables into ranged control inputs; list any document the new alias-timing rule or clamping could affect.
- [x] 1.3 Render every checked-in patch and example through the kernel path and store signed reference hashes as the pre-change baseline for task 6.3. (`render_baseline_tests.rs`; digests in `src/rust-engine/tests/fixtures/modulation-baseline/render-digests.txt`.)

## 2. Modulator scope and reset

- [x] 2.1 Write failing prepared-graph tests for: two held voices with independent in-region `adsr` and one shared outside `lfo` (known signed level per voice); a stolen voice with advanced `adsr`, `slew` and `lfo` rendering identically to a fresh voice; a shared `lfo` continuing its phase across a new note.
- [x] 2.2 Make them pass; change production code only if a test exposes a gap (the audit expects the behaviour to exist already), and record which tests passed without change. (All three 2.1 tests passed with no production change.)

## 3. Combining primitives

- [x] 3.1 Write failing tests for `control_multiply`: definition exposes control inputs `base` and `factor` (default 1.0) and control output `value`; signed product through the kernel path with zero allocations; unconnected `factor` leaves `base` unchanged; an audio cable into `factor` fails preparation with the port type diagnostic; renders inside a `poly` region.
- [x] 3.2 Add `control_multiply` following the "adding a primitive" guide in `graph_processor/module_runtime.rs`; pass 3.1 and add the new file to the realtime guard and strict coverage lists.
- [x] 3.3 Write failing tests for `semitones_to_ratio`: definition and unit; 12, -12, 7 and 0 semitones give 2.0, 0.5, 1.498307 and 1.0; zero allocations; a voice whose pitch is note ratio × ratio(7 + 5 semitones summed in a `control_mixer`) renders at twice the unmodulated frequency (assert by period in samples).
- [x] 3.4 Add `semitones_to_ratio` the same way; pass 3.3.
- [x] 3.5 Write and pass the base-and-depth tests on existing primitives: a cable replaces a destination default; `curve_mapper` linear with value 0.5, scale 0.4, offset 0.3 gives 0.5; scale -0.4 gives 0.1; a unipolar `lfo` through scale 2.0 and offset -1.0 spans -1.0 to 1.0.
- [x] 3.6 Write and pass the chained product test: base 0.5 × envelope 0.8 × velocity 100/127 into `gain.gain` over a constant 1.0 signal.

- [x] 3.7 Write and pass the base-plus-depth tests through the kernel path using existing `control_mixer` and `control_multiply`: base 0.5 + source -0.5 × depth 0.4 reads 0.3; a parameter base 0.5 and a macro 0.5 at depth 0.4 read 0.7, macro 0.0 reads 0.5, parameter 0.2 reads 0.4. Record whether any production change was needed (none is expected). (Both tests passed with no production change.)

## 4. Units and destination clamping

- [x] 4.0 Widen `gain.gain`'s declared range to -4.0..4.0 test-first (definition test, and a rendered -1.0 over 0.5 audio giving -0.5); confirm `tests/fixtures/plugin-ui-knob.yaml` and `PluginLiveProcessorTest.cpp` still hold. (Range widened and both tests pass; the fixture's -1..1 `level` now lies inside the port's range. CMake build of `5b62cf4c` exited 0 and full CTest passed 102/104; the only failures, `slint-library-inventory` and `trigger-native-ui`, fail identically on `main`.)

- [x] 4.1 Add the unit vocabulary as named constants on the owning kernel type and declare a unit on every ranged built-in control input except the ADSR time inputs, which go on one explicit, named exemption list referencing #62.
- [x] 4.2 Add a guard test that enumerates the built-in registry and fails naming the definition and port for any ranged control input without a unit that is not on the exemption list; prove it by temporarily removing one unit and reading the diagnostic.
- [x] 4.3 Write failing tests for clamping: `gain.gain` (-4.0 to 4.0) fed 9.0 over 0.5 audio renders 2.0; fed -9.0 renders -2.0; fed -1.0 renders -0.5; base 0.9 + source 1.0 × depth 0.4 into a 0.0..1.0 input reads 1.0; unranged `control_multiply.base` fed -250.0 reads -250.0; zero allocations with out-of-range cables.
- [x] 4.4 Capture each control input's declared range in the render plan at preparation and clamp the finalised input buffer once per step; pass 4.3 without changing any DSP function's own clamp. (`spectral_processor.threshold` is exempt and `adsr.decay`'s lower bound moved to 0; see `inventory.md`.)

## 5. Update timing

- [x] 5.1 Write failing tests: built-in definitions expose `next_event` on `start_offset`, `variation`, `slice_index` and any other latched input found in 1.1, and `live` elsewhere; a parameter mapped to one of them with no declared timing reports `next_event`; a parameter named `start_offset` mapped to `gain.gain` reports `live`; a parameter declaring `live` on a `next_event` port fails to load with a diagnostic naming the parameter and both timings.
- [x] 5.2 Add update timing to control input ports, declare it on the built-ins, derive alias timing from the mapped port, delete the name heuristic in `kernel/document.rs`, and add the ordering check with a named diagnostic code; pass 5.1. (A parameter that fans out takes the least immediate timing of its inputs. Timing is not derived through a `$LIB` package instance, which is unresolved when the document loads; see `inventory.md`.)
- [x] 5.3 Write and pass rendered timing tests: changing a `next_event` input mid-note leaves the sounding voice's output unchanged and the next note uses the new value; changing a `live` level input at a block boundary affects that block's samples. (Characterization: the DSP already behaved this way, so no production change; a fault that re-reads `slice_index` mid-note fails the latched test.)

## 6. Velocity and regression proof

- [x] 6.1 Write and pass velocity tests: unrouted velocity 32 versus 127 renders identically; routed velocity 100 into `gain.gain` renders 100/127; velocity 64 through an exponential `curve_mapper` renders (64/127)²; the intrinsic holds its value through the release until the voice is freed.
- [x] 6.2 Add a documented example patch showing base gain × envelope × velocity, pitch with a semitone offset, and a macro modulating a parameter in the base + source × depth form, loadable by the CLI and covered by the example-loading test. (`examples/patches/modulation-base-and-depth.yaml`.)
- [x] 6.3 Re-render every patch and example from 1.3 and compare with the baseline; list each difference in this change with its cause and resolution (patch corrected or declared range widened), and update fixtures only for differences resolved that way. (No differences; see `inventory.md`.)

## 7. Verify and deliver

- [x] 7.1 Map every scenario in `specs/modulation-semantics/spec.md` to a proving test in `spec-tests.map` after syncing, with no `todo` entries for this change; run `scripts/check-spec-coverage`. (All 32 scenarios mapped, none `todo`; 767 criteria, 528 mapped, 239 pre-existing `todo`.)
- [x] 7.2 Run the full engine suite, clippy with `-D warnings`, `scripts/check-rust-coverage` with every new production file `strict`, the kernel-retirement check, the realtime-safety script, the CMake build and CTest, and `openspec validate --strict`; record results and any bounded gap. (Rust gates at `1351f385`, whose Rust code is unchanged on `main`: 1256 library tests, clippy, coverage, kernel-retirement, spec-coverage and realtime-safety pass. On `main` at `8e1307f7`: CMake build exit 0; CTest 102/104, failing only `slint-library-inventory` and `trigger-native-ui`, which fail identically without this change. Bounded gap: strict OpenSpec validation passed under CLI 1.6.0; after the upgrade to 2.4.2 it fails only on the new warning that four requirements exceed 500 characters, while non-strict validation passes. Splitting those requirements is a follow-up shared with 17 other main specs. Mutation testing and clamp-cost measurement were not run.)
- [x] 7.3 Review for refactoring now that behaviour is covered (redundant per-function clamps are a recorded follow-up, not part of this change); obtain an independent completion review of the exact candidate, then publish and update issues #8 and #9 and the handoff. (No refactor taken beyond the recorded follow-up. Independent reviews: PASS on `ab78ec93`, `b565295c` and `8e1307f7`. Published on `main`; #8 and #9 and the handoff updated.)
