## 1. Spread the block's work

- [x] 1.1 [frontier] Characterize first: a long signed response matches direct convolution, and a reset part-way
      through a block leaves silence.
- [x] 1.2 [frontier] Test first: no 32-sample window computes more than its share of partition products.
- [x] 1.3 [frontier] Sum the products of older blocks evenly while the next block is gathered.
- [x] 1.4 [standard] Measure the callback load again and record it here.

      Worst callback in each block, 99th percentile, as a share of its deadline (stereo, 48 kHz, release profile,
      Ryzen 9 5900X, old and new code in the same run). The average is unchanged within noise.

      The 10 s rows vary between runs: the proposal's table is an earlier run of the old code, and the reviewer, on a
      busier machine, measured 23-29% after the change.

      | Impulse response | Buffer | Before | After |
      |---|---|---|---|
      | 2 s | 32 | 27% | 3% |
      | 5 s | 32 | 66% | 7% |
      | 10 s | 32 | 225% | 15% |
      | 10 s | 64 | 92% | 17% |
      | 10 s | 128 | 46% | 14% |

## 2. Verification

- [x] 2.1 Sync the delta spec and map its scenarios in `spec-tests.map`.
- [x] 2.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [x] 2.3 Independent completion review PASS, merge, update #62.
      Review PASS on 18ae2cd1. CTest 94 passed, 8 web tests skipped, 2 failed as before this change
      (`slint-library-inventory`, `trigger-native-ui`).
