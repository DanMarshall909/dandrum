## 1. Cutoff range

- [x] 1.1 [frontier] Record the samples of every checked-in document before the change.
- [x] 1.2 [frontier] Test first: the ends and thirds of the control, and an unset filter at 400 Hz.
- [x] 1.3 [frontier] Extend the curve and move the default.
- [x] 1.4 [frontier] Convert the patches; compare every document's samples with 1.1 and record the largest difference.

      177 renders (each document at default, lowest and highest controls): 145 bit-identical, 32 differ by at most
      4.8e-7 per sample, at least 139 dB below their signal.

- [x] 1.5 [standard] Test the spectral threshold clamp just above 0 dBFS.
- [x] 1.6 [frontier] Keep the Moog ladder a stable low-pass above a sixth of the sample rate, which review of
      0a05f814 found it was not.

      One render changes: `tb303-acid.yaml` at its highest controls, which was a Nyquist oscillation before this change
      too (99.99% of its energy above 22 kHz, now 0.1%).

## 2. Verification

- [x] 2.1 Sync the delta spec and map its scenarios in `spec-tests.map`.
- [x] 2.2 Run cargo test, clippy, coverage gate, realtime-safety, spec-coverage, CMake build and CTest.
- [x] 2.3 Independent completion review PASS, push, update #62.
