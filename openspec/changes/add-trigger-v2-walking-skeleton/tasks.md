# Tasks: Trigger v2 Walking Skeleton

- [x] 1. Add OpenSpec delta specs (`latency-compensation`, `trigger-v2-walking-skeleton`) and validate strictly.
- [x] 2. Implement `LatencyPlan::node_latencies()` and `PreparedKernelInstrument::latency_report()` with TDD tests and 100% engine coverage.
- [x] 3. Implement lock-free stereo output peak metering (`runtime.rs`) and `v3` named-JSON protocol (`protocol_v3.rs`, `parameters.rs`) with bounded `document.latency` projection and unfrozen sampler surface.
- [ ] 4. Create `web/trigger-v2/` with pure authored `D8` primitives, CSS design tokens, narrow context hooks, `ComponentRegistry`, `V3NativeClient`, `PreviewClient`, Simple Sampler panel, Latency popover, Playbar, and Fault Log drawer.
- [ ] 5. Register `trigger-v2` in `scripts/demos.json` and `README.md`, add Node + Playwright tests, map scenarios in `spec-tests.map`, and verify full Rust, Web, native-build, and CTest checks.
