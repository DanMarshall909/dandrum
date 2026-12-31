# Agent Notes

## Which reader are you?

- **Building an instrument, a sound or a track for a musician with Dandrum?** Start with the `dandrum-instrument`
  skill in `.agents/skills/` (linked from `.claude/skills/`). Work in the musician's own folder and leave this
  repository unchanged. The sections below are not for you, apart from "Guiding Principles".
- **Changing Dandrum itself?** Everything below applies. To add a product (a plugin or an app under `products/`),
  use the `dandrum-new-product` skill.

## Project Shape

- This is a C++20 CMake/JUCE host and plugin plus a Rust engine crate. The headless graph model lives in
  `src/rust-engine/src/kernel/`; preparation and rendering live in `preparation.rs` and `graph_processor/`.
  `core.rs` also remains for the older engine path during migration.
- Root `CMakeLists.txt` builds the Rust crate, the `dandrum-drum-machine-demo` JUCE console app, the `dandrum-plugin`
  JUCE plugin, and C++ test executables. CTest runs Rust, C++, JavaScript, spec-coverage, and static checks.
- JUCE owns audio/MIDI device IO; Rust owns DSP/event state and prepared graph execution behind a C FFI boundary.
- `third_party/JUCE/` is vendored JUCE; do not edit it unless the task is explicitly about vendored JUCE changes.

## Build And Run

- Use `./demo` to list maintained demos and `./demo <name>` to prepare and launch one. Whenever adding, renaming,
  moving or removing a launchable demo, update `scripts/demos.json`, relevant launcher tests and README documentation
  in the same change. Keep real-engine embedded apps and silent/browser previews clearly labeled. Verify CTest's
  `demo-launcher`, `demo-launcher-inventory` and `demo-launcher-boundaries` checks; the inventory guard enforces native
  target/artifact and React dev-package registration.
- Configure/build/run with the README commands: `$HOME/.local/bin/cmake -S . -B build`,
  `$HOME/.local/bin/cmake --build build`, `./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo`.
- MIDI input commands: `./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo --list-midi-inputs`,
  `./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo --midi-input 0`.
- Synthetic MIDI test command: `./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo --test-midi-note 60`.
- CMake uses the managed Cargo driver with the underlying Cargo at `$HOME/.cargo/bin/cargo`.
- JUCE configure needs native Linux dev packages from `README.md`; without them CMake can fail while building `juceaide`
  on missing headers such as `X11/Xlib.h`.
- Rust unit tests: `./scripts/cargo test --manifest-path src/rust-engine/Cargo.toml`.
  Use the managed driver for ordinary builds/tests and LLVM coverage so compatible intermediates remain warm
  and the `.ai-rules.json` admission/retention budget applies. Current warm state is preserved when capacity
  is insufficient. Investigate interrupted-producer markers and leases before recovery; never remove a marker
  while its producer or children remain active. Raw Cargo and unrelated native outputs remain unmanaged.
- Rust mutation tests (install once with `cargo install cargo-mutants`):
  `$HOME/.cargo/bin/cargo mutants --manifest-path src/rust-engine/Cargo.toml`. Record scope, tool version and elapsed
  time for the actual run; an earlier duration does not predict the current engine's full scope.
  File selectors are crate-relative: verify a focused owner without execution using
  `$HOME/.cargo/bin/cargo mutants --manifest-path src/rust-engine/Cargo.toml --list-files --file src/preparation.rs`.
  A zero exit with an empty listing does not prove that the intended owner was selected.
- CI-ready test path: configure/build with CMake, then run `ctest --test-dir build`.

## Development Practice

- Use only the primary checkout; do not create additional Git worktrees. Switch branches in place after preserving
  unfinished work, serialize implementation and heavy builds, and let independent reviewers use read-only access
  to this checkout. Disposable source-free test snapshots remain test fixtures, not persistent development checkouts.
- Ensure full coverage of changed code before making changes. Check existing test coverage first; if gaps exist, add
  tests that characterize the current behavior before modifying it. Only then make the change and verify everything
  passes.
- Use TDD for implementation work: write or update a failing test that describes the behavior first, run it to confirm
  the failure when feasible, then add the smallest production change that makes it pass.
- Keep tests close to the behavior under development. Prefer Rust unit tests for engine core behavior and acceptance
  tests only for end-to-end CLI/rendering behavior.
- Keep tests requiring human input or visual approval exceptional. Prefer automated assertions for interaction,
  rendering and end-to-end behavior. Before requesting a manual run, identify the criterion automation cannot prove
  and the evidence the run must capture. Reuse valid manual evidence; repeat a human or visual approval test only
  when a relevant change or concrete evidence gap makes it necessary, and record that reason.
- Before changing system behavior, explain what behavior is changing, why it should change, and which tests specify it.
- Every new behavior must be specified by a test before implementation. Tests should describe externally observable
  behavior, not implementation minutia.
- After completing and verifying behavior work, proactively look for refactoring opportunities before moving on. Split
  or extract code only after the behavior at that boundary is covered by tests, and require 100% coverage for any newly
  extracted module before committing it.
- Run mutation tests periodically (`cargo-mutants`) to catch weak or missing test coverage, especially after
  implementing path-critical DSP or control-flow behavior.
- Before a mutation or coverage run, check free disk space and the size of existing build targets. When space is tight,
  select changed code and focused unit tests, use `cargo mutants --copy-target false`, and clean only disposable outputs
  from that run afterward. Preserve reusable `build/`, Cargo target directories, and installed dependencies during
  cleanup, even when Git ignores them. If reclaiming that space is necessary, explain the rebuild cost and get explicit
  direction before deleting it.
- Dan authorizes deleting task artifacts confirmed to have no future use without further approval. Verify ownership,
  stop their workers and retain required evidence before deletion. Preserve artifacts whose future value is uncertain;
  reusable builds, caches and dependencies with an identified future use still follow the approval rule above.
- Keep `.git/codex/` evidence compact at ticket closeout: strip raw coverage exports, object archives, test-result
  trees, and temporary build snapshots once a ticket merges, retaining only compact JSON/Markdown summaries, logs, and
  verdicts; route heavy raw run evidence to `/mnt/e-media` when available.
- Rely on normal automatic Cargo generation retirement under the 44 GiB managed retention budget in `.ai-rules.json`
  (do not set `DANDRUM_CARGO_PRESERVE_GENERATIONS=1` unless a specific task explicitly requires freezing old generations).
- For DSP and mixing tests, assert a known signed output value or waveform as well as relationships between renders.
  Relative comparisons alone can pass when both paths share the same incorrect transformation.
- When testing a composed voice or graph, exercise a representative child module that produces the output or event;
  direct mappings from voice intrinsics prove wiring only. Assert rendered output and lifecycle behavior, and reject
  unsupported child steps during preparation instead of silently rendering silence.
- The checked-in pre-commit hook (`.githooks/pre-commit`) runs the Rust coverage gate. It skips the gate, and says so,
  only when every staged path is Markdown, under `openspec/`, or `spec-tests.map`; `test_coverage_hook.py` fails if an
  engine source starts naming those files.
- The checked-in pre-push hook (`.githooks/pre-push`) runs `cargo test` and reports the current user-directed mutation
  exclusion; it does not launch mutation jobs. Any separately authorized mutation belongs to the post-session workflow.
  The hook runs only when Git's configuration installs it: inspect `git config --get core.hooksPath` and the active
  pre-push entrypoint before claiming enforcement.
  `DANDRUM_CARGO` can select an explicit Cargo executable for calibrated hook tests; the default remains
  `$HOME/.cargo/bin/cargo`. Do not bypass hooks without explicit task authority.
- For long mutation runs, follow the shared `coverage-and-mutation` workflow: retain raw logs outside model context,
  record effective owner/test scope, outcome counts and supported setup/execution timings, and collect compact results.
  Mark unavailable phase data explicitly. Keep focused changed-file checks distinct from required full-owner evidence;
  independently assert DSP behavior and retain separate real host/end-to-end checks.
- When asserting multiple ports of the same type on the same module definition, use the macros already established in
  `src/rust-engine/src/builtins/tests.rs`: `assert_control_inputs!`, `assert_audio_inputs!`, `assert_audio_outputs!`.
  These accept an unbounded list of port names after the definition, avoiding repetitive single-port calls. Define new
  macros in the same file (before the `#[test]` functions) following the same `macro_rules!` repetition pattern if
  additional port types are needed.
- Teach Rust through this project as work proceeds: the user is an experienced C# programmer new to Rust, so briefly
  explain Rust syntax, ownership/borrowing, traits, macros, modules, error handling, and testing patterns when they
  appear, without turning implementation updates into long tutorials.
- Teach modern C++ through this project when C++ code changes: the user used C++ ~30 years ago and is now primarily a C#
  developer, so briefly introduce post-2000 language/library features when they appear (drawing C# analogies where
  helpful), without turning implementation updates into long tutorials.
- Follow `docs/nomenclature.md` for user-facing names in specs, examples, docs, and comments. Internal Rust types may
  keep established implementation names where changing them would create churn without improving the public model.
- Add a product with `./scaffold new` and extend it with `./scaffold add`; never create or copy a folder under
  `products/` by hand, and never edit a generated file (`product.cmake`, `generated/`, the page's entry, build
  configuration and product details). Change `product.json` or `bindings.json` and run `./scaffold regenerate`.
  A change to a template in `scripts/scaffold-templates/` is made in its reference product in the same commit.
  `./scaffold check` (CTest `scaffold`) enforces all of this. See the `dandrum-new-product` skill.
- Add a new built-in primitive only when:
    1. it is performance-critical,
    2. it is reusable across many instruments,
    3. it needs realtime-safe internal state,
    4. it is awkward or unsafe to express as YAML composition,
    5. it has clear testable DSP behaviour.
- Do not mark OpenSpec implementation tasks complete until the related tests and relevant build/test commands pass, or
  until any unavoidable verification gap is documented.
- Every spec acceptance criterion (each `#### Scenario:` in `openspec/specs/**/spec.md`) must be proven by at least one
  test, tracked in `spec-tests.map` and enforced by `scripts/check-spec-coverage`. Completing a ticket includes: for
  each AC the change adds or touches, add or confirm a `test` line that genuinely proves the AC (not just exercises the
  code), and remove the `todo` ratchet entry. If a scenario's text changes, its fingerprint drifts and the check fails;
  re-review whether the mapped tests still prove the AC, then re-affirm with `scripts/check-spec-coverage
  --update-fingerprints`. Updating the fingerprint is the recorded act of "I reviewed that these tests prove this AC" —
  do not run it blindly to silence the gate.
- Treat each verified material change as a commit boundary. Before committing, inspect `git status`, `git diff`, and
  recent log, stage only the intended files, and commit the focused change separately from unrelated work.
- Always keep ticket progress current: whenever completing a verified slice, milestone, or push, update the relevant
  GitHub issue(s) (and epic when applicable) with evidence-backed progress comments or checklist updates—citing
  branch/commit, verified commands/results, and remaining work—and update OpenSpec `tasks.md` where applicable. Follow
  `track-github-work`: keep GitHub Issues as the single workflow authority and close issues only when all acceptance
  criteria and merge/completion rules are met.

## Current Technical Debt

- MIDI callbacks and audio callbacks share the Rust engine through a simple JUCE `CriticalSection`. This is acceptable
  for the proof, but should become a lock-free event queue before serious realtime work.

## OpenSpec Workflow

- Use `openspec list --json` to identify current changes. For the selected change, read
  `openspec status --change "<name>" --json` and `openspec instructions apply --change "<name>" --json` rather than
  guessing artifact paths.
- For implementation work on an OpenSpec change, follow the apply workflow: read all `contextFiles` returned by
  `openspec instructions apply`, implement the next pending task(s), verify with relevant tests/build commands, then
  update the task checkbox in the change's `tasks.md`.
- Do not skip ahead or broaden scope without checking the OpenSpec task list. If a task is unclear, pause and ask rather
  than inventing requirements.
- Use the repo-local OpenCode shortcuts/skills when they match the user's intent: `/opsx-propose` for new changes,
  `/opsx-explore` for investigation/requirements discussion, `/opsx-apply` for implementation, `/opsx-sync` for syncing
  accepted delta specs, and `/opsx-archive` after a completed change is verified.
- OpenSpec 2.x installs its skills in `.agents/skills/`, linked from `.claude/skills/`; refresh them with `openspec update`.
  The repo-local OpenCode shortcuts in `.opencode/commands/` and the `openspec-route-task` skill in `.opencode/skills/`
  are hand-edited and kept.
- When a task in `tasks.md` begins with `[frontier]`, `[standard]` or `[mechanical]`, that tag is the minimum model tier
  for the task. Before editing, follow `.opencode/skills/openspec-route-task/SKILL.md`: continue only on a model known
  to meet the tier, otherwise hand the task off, and escalate to frontier on any trigger that skill lists. Re-check for
  each next task. This rule lives here because `openspec update` regenerates the skills in `.agents/skills/`.
- Run OpenSpec validation before finalizing or archiving a change, and document any unavoidable verification gaps in the
  response. The gate is `openspec validate` without `--strict`: strict mode also fails on the 500-character requirement
  length warning, which is a style limit. Write new requirements within the limit and shorten an older one when its spec
  is next edited.
- Before archiving a change, run `scripts/check-spec-coverage`: every AC synced into the main specs by that change must
  be mapped to a real test in `spec-tests.map` (no lingering `todo` for the change's own scenarios).

## Guiding Principles

- The theme, in the owner's words: "How does this empower the musician to create what they're after, NOT how do I make
  this like everything else." Judge how an instrument is played, and what the platform offers, by this first. See
  `docs/vision.md`.
- Follow convention where it makes little difference to the musician. Towards hosts, the engine and plugin behave as a
  plugin developer would expect unless there is an excellent reason not to. For any choice about parameters, automation,
  modulation, MIDI, presets or host behaviour, find the convention shared by VST3, AU, CLAP and mainstream synths first
  and adopt it by default. Record any deviation with its reason in the owning spec or design, and raise it with the
  owner instead of deciding silently.
- Use domain terms for names in the engine, YAML, parameters and files: `gain`, not `awesomeness`. Push back on a name
  that is not a domain term, and follow `docs/nomenclature.md`. A screen may show any label it likes; translate at the
  screen and keep the domain term underneath.
- Push back to a degree. Where a request departs from convention and convention would cost the musician nothing, say so
  and offer the conventional form. Where the departure is how they want to play, build it. How an instrument is played
  has no convention to follow.

## Architecture Constraints From Specs

- The headless engine core stays independent of CLI, GUI, plugin, and realtime audio driver/front-end code.
- Patches and defined modules use the same YAML graph shape with named, typed ports. Multiple cables may enter only
  a port declared with summing multiplicity.
- `poly` owns voice allocation inside a bounded poly region; there is no graph-wide voice scope in the unified kernel.
- Feedback cycles require an explicit `feedback_delay` boundary; an ordinary delay effect does not legalize a cycle.
