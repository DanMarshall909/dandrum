## 1. Non-finite values

- [x] 1.1 Test first: `+Inf`, `−Inf` and NaN cabled into `gain.gain` render the audio at the default gain of 1.
- [x] 1.2 Replace non-finite samples with the declared default in the input clamp.

## 2. Spectral threshold

- [x] 2.1 Test first: the default gate silences a signal below −40 dB; a cabled −100 dB passes it; a value outside the
      range is clamped.
- [x] 2.2 Read the threshold as decibels and remove the clamp exemption list.

## 3. ADSR times

- [x] 3.1 Test first: times between 0 and 1 ms, beyond the old limits, and zero-length stages.
- [x] 3.2 Read the times as milliseconds, declare the `ms` unit and remove the unit exemption list.

## 4. Saturator defaults

- [x] 4.1 Test first: an unconnected saturator applies no offset.
- [x] 4.2 Declare `drive`, `bias` and `curve_select` with neutral defaults.

## 5. Verification

- [x] 5.1 Sync the delta specs, map every new scenario in `spec-tests.map`, re-record affected render baselines.
- [x] 5.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [x] 5.3 Independent completion review PASS, merge, update #62.
