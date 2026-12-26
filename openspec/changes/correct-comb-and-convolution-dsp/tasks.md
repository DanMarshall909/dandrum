## 1. Comb filter

- [x] 1.1 Write failing tests: cutoff 0.5 / 0.0 / 1.0 at 48 kHz give delays 120 / 2400 / 6; impulse returns at exactly the delay with signed values; lengthening mid-stream keeps held samples in order; zero allocations across the cutoff range; update the kernel-path comb table case.
- [x] 1.2 Expose the cutoff curve's frequency limits as constants, implement the fixed-length line with a moving read tap, and map cutoff through the shared curve; pass 1.1.

## 2. Convolution

- [x] 2.1 Write failing tests: three-tap response spanning three partitions; constant input through 600 taps settles at 6.0; dry impulse arrives at frame 512; half-wet unit response; multi-partition zero-allocation through the kernel path; reset clears the tail.
- [x] 2.2 Implement the frequency-domain delay line, single inverse transform, overlap save and delayed dry tap; pass 2.1 and update existing tests whose expectations assumed an undelayed dry signal.

## 3. Verify and publish

- [x] 3.1 Run Rust tests, clippy, coverage gate, realtime-safety and kernel-retirement checks, render baseline, CMake build and CTest; record results here. (1,263 Rust lib tests pass; clippy `-D warnings`, coverage gate, realtime-safety and kernel-retirement pass. Render baseline re-recorded for `minimal-convolution.yaml` only: rounding-level change, the new sum matches the exact value. CMake build exit 0; CTest 102/104, the two failures `slint-library-inventory` and `trigger-native-ui` fail identically on `main`.)
- [x] 3.2 Sync the delta specs to main specs, map every new scenario in `spec-tests.map`, run `scripts/check-spec-coverage` and `openspec validate`.
- [x] 3.3 Independent review PASS on the exact candidate; merge, update #62, replace the handoff. (PASS on `c6e8168e` and on `8e29e071` after nits; merged to `main`.)
