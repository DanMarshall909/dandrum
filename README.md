# Dandrum

Headless-first OSS virtual instrument experiment.

## Build your own instrument

Dandrum is a platform for building the instrument you want to play: see [what Dandrum is for](docs/vision.md).
Clone this repository, open it with your AI agent and say what you want to make. The agent starts from the
`dandrum-instrument` skill in `.agents/skills/`, which leads to skills for setting up, making a sound, making a
groove, and three styles: deep house, glitch-hop and jazz. Your work stays in your own folder.

## Launch demos

From this repository, run `./demo` or `./demo --list` to see demo names, descriptions and source checkouts. Launch one with:

```bash
./demo tb303                          # embedded standalone, real audio
./demo react303                       # embedded React standalone, real audio
./demo react-trigger                  # full sampler shell in JUCE, real sample playback
./demo sampler                        # embedded sampler standalone, real audio
./demo filter-slint                   # experimental native Slint filter effect
./demo filter-jive                    # experimental native JIVE filter effect
./demo trigger-slint                  # silent native Slint macro performance preview
./demo slint-library                  # complete guide component catalog, silent native UI
./demo sampler-slint                  # advanced native sampler editor, silent mock engine
./demo groovebox                      # step sequencer that hosts CLAP and VST3 plugins, real audio
./demo patch-player                   # play and edit any YAML synth, real audio
./demo patch-player-fx                # play and edit any YAML effect, real audio
./demo filter                         # Filter effect product — high-pass, bell and low-pass from one patch, real Rust audio
./demo starter-instrument             # Starter instrument product — a sine wave with an envelope from one patch, real Rust audio
./demo starter-effect                 # Starter effect product — a level control from one patch, real Rust audio
./demo starter-app                    # Starter app product — a sine wave with an envelope in a window of its own, real Rust audio
./demo studio -- ~/Music/my-studio    # open a studio folder: patches, a script and pages, changed while it plays
./demo --built studio -- ~/Music/my-studio    # the same, run as it was last built and with nothing compiled
                                      # (make one first with ./scaffold new studio ~/Music/my-studio)
./demo drums --list-midi-inputs
./demo drums --midi-input 0
./demo trigger -- --port 8324          # silent React shell in a browser
./demo trigger-v2 -- --port 8324       # Trigger v2 Simple Sampler walking skeleton (browser preview)
./demo groovebox-pads                 # the groovebox's drum pad screen alone, silent browser preview
```

The launcher uses this checkout first, then registered Dandrum Git worktrees in pathname order. It prints the selected checkout, builds only the requested native target, and installs locked npm dependencies when missing or older than the package lock. Demos absent from all those checkouts are listed as unavailable. Native demos need the CMake/Cargo/JUCE prerequisites below; React previews also need a Node version supported by their package and npm.

`studio` opens the folder you give it. `./demo --built studio -- check` says what it needs that is missing on this computer. While a studio is open every change is kept in its own git folder; `save`, `versions`, `timeline`, `changes`, `restore`, `note` and `forget` work on that, and `./demo --built studio -- --help` lists them. `build/dandrum-studio_artefacts/dandrum-studio render <folder> --bars <number>` instead writes what that studio plays into its `render` folder, with no sound card or display. A studio needs Node at run time, and `npm ci --prefix web/studio-runtime` once; the launcher does that for you.

Embedded WebView demos also need GTK3 and WebKitGTK development packages on Linux.

Native launches preserve the configured CMake build type. With a multi-config generator they choose Release if available, otherwise the first configured type, and run the executable from that configuration.

`react303` and `react-sampler` embed React in JUCE and use the Rust engine. They use an isolated `build/demo-webview/` configuration so an existing native-only build keeps its settings. `react-trigger` embeds the full React sampler shell with real sample playback in `build/trigger-webview/`; supported sample edits prepare through the native engine before publication. `tb303-web` and `sampler-web` are browser panel previews that require the JUCE host bridge for audio. `trigger` uses a silent mock engine; `trigger-v2` is the Simple Sampler walking skeleton browser preview with Web Audio audition; `instruments` is a visual design prototype; `groovebox-pads` is the groovebox's drum pad screen without the groovebox, so it is silent. Browser demos stay in the foreground and print their URL; open that URL in your browser. Ctrl+C stops the demo. Existing dev servers keep running; pass another `--port` if necessary.

Move the full Trigger standalone by dragging its system title bar. Its title follows the current patch, for example `trigger - Advanced Drum Kit`. The Options menu provides audio/MIDI settings and state save, load and reset actions. The sampler's size choices resize the editor inside the window.

`filter` is a product: a plugin of its own made from one patch and a short declaration, with no plugin source code of
its own. See [Products](#products).

`filter-slint` and `filter-jive` are [experimental stereo filter effects](spikes/filter-ui/README.md) with native framework UIs and real Rust audio. They process stereo input and can use an optional audition-generated test signal. The launcher enables their opt-in dependencies in an isolated Release/native-only `build/filter-ui-spikes/` configuration and skips npm preparation. These experiments do not migrate the production instrument UIs.

See the [React editor performance measurements](docs/resource-measurements/2026-10-07-react-ui-performance/README.md) for CPU, memory and control latency before and after optimization, including platform and verification limits.

`trigger-slint` is a silent native Slint preview of Trigger's eight macro controls. It uses the opt-in `DANDRUM_BUILD_TRIGGER_SLINT=ON` target in the same isolated Release/native-only `build/filter-ui-spikes/` configuration and skips npm preparation. See [the preview development guide](spikes/trigger-slint/README.md) for UI authoring and native verification commands.

`slint-library` is the [reusable DanDrum Slint design library](ui/slint/README.md): all 29 guide components, a themed scrollbar, composable subcomponents, and a six-page catalog. It uses the maintained design guide and shared tokens. Install the Slint 1.18.1 C++ SDK and set `CMAKE_PREFIX_PATH` to its directory. Its isolated `DANDRUM_SLINT_LIBRARY_ONLY=ON` build needs a C++20 compiler and CMake; it does not configure JUCE, Rust, Node, or audio. Windows users can run `python scripts/demo_launcher.py slint-library`.

`sampler-slint` launches the [advanced sampler Slint editor](ui/advanced-sampler/README.md) from its independent `DANDRUM_ADVANCED_SAMPLER_ONLY=ON` build. It uses Slint 1.18.1 and a silent mock engine adapter. Native binding tests run without a display; pointer and screenshot tests support `--headless` and use a private virtual display.

[![Made with Slint](ui/advanced-sampler/assets/MadeWithSlint-logo-dark.svg)](https://slint.dev)

Maintain demo registrations in [scripts/demos.json](scripts/demos.json) whenever a demo is added, renamed, moved or removed. Native entries can set `nativeOnly`, `buildDirectory`, and `cmakeOptions` (CMake definitions without the `-D` prefix); omitted fields preserve the normal build and React settings. `servedFrom` names a package that the program runs from its sources, so it is installed and not built. Update launch tests and relevant documentation in the same change. CTest's `demo-launcher-inventory` check rejects unregistered JUCE standalone, console, GUI and direct CMake application targets, incorrect native artifact paths and unregistered local React dev packages. Run `python3 -m unittest discover -s tests/python -p 'test_demo_*.py'` for focused launcher checks.

## Direct Rust VST3 foundation

The experimental direct Rust Trigger VST3 adapter in `src/vst3-adapter` now
has processor/controller ownership, bounded standard messaging, signed audio/MIDI,
automation curves, portable state and shared editor foundations. Cargo's native
editor feature remains opt-in. It now attaches a real fixed-size X11/WebKit
child and waits for an authenticated standard-message namespace before loading
the application. Native boundary tests cover painting, parent survival, cleanup,
delayed startup, scoped host gestures, live feedback and production React native
sample acquisition, mapping and signed native Undo/Redo across editor recreation.
Current tests also cover actual editing during clean allocator-audited callbacks
and code residency after UI-thread exit. This remains experimental: installed/offline
REAPER acceptance and full product qualification are tracked in
[issue #45](https://github.com/DanMarshall909/dandrum/issues/45).
See the [foundation evidence](docs/migrations/evidence/trigger-vst3-foundation-2026-11-17/README.md).
The existing JUCE and CLAP products remain available.

## First Sound

The first milestone is deliberately tiny: prove the JUCE wrapper can open the default audio device while Rust owns the
sample generation.

Native Linux dependencies for JUCE:

```bash
sudo apt install -y libasound2-dev libx11-dev libxext-dev libxinerama-dev libxrandr-dev libxcursor-dev libxrender-dev libfreetype6-dev libfontconfig1-dev libgl1-mesa-dev libcurl4-openssl-dev
```

The default WebView build also requires Node.js and npm. Install the React test
dependencies from the checked-in lockfile before configuring:

```bash
npm ci --prefix web/sampler
$HOME/.local/bin/cmake -S . -B build
$HOME/.local/bin/cmake --build build
./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo
```

This uses JUCE as the wrapper/host side. The current binary links a Rust static library from `src/rust-engine/` and
calls it from the JUCE audio callback.

Rust commands use `./scripts/cargo`, for example
`./scripts/cargo test --manifest-path src/rust-engine/Cargo.toml`. CMake, the
pre-push hook and the coverage driver use the same managed cache. The qualified
toolchain is Cargo/Rust 1.96 with cargo-llvm-cov 0.8.7. Put the Cargo subcommand
first; command-line configuration and build-directory overrides are refused.
Tool installation, destructive cleaning and mutation use their separate workflows.
CTest's `rust-engine-clippy` checks all engine targets with warnings treated as errors.

Compatible builds share intermediate artifacts under the common Git directory;
final products stay private to their build directories. Ordinary source edits
retain incremental state. Coverage has separate instrumented storage and fresh
profiles. Compiler, dependency or Rust-flag changes select another generation.
Coverage ignores an exported ordinary `CARGO_TARGET_DIR` and uses its own managed
target; a coverage `--target-dir` override is refused to protect ordinary products.
An existing warm target can be explicitly registered with
`python3 scripts/cargo-cache.py --ordinary "$PWD/src/rust-engine/target" adopt`;
registration preserves it at that path and requires an otherwise empty managed
generation. New clones need no registration.

The `.ai-rules.json` policy allows 44 GiB of retained managed Cargo data, reserves
8 GiB of free disk, and admits a producer only when its 8 GiB growth allowance
fits. Inactive owned generations are retired only when capacity is needed. If
the current warm cache cannot fit, the command stops and explains the conflict.
Completion measures actual growth; this is an admission limit, not a filesystem
quota. Raw `$HOME/.cargo/bin/cargo` invocations and unrelated build directories
are outside this policy. Use the managed commands consistently and serialize
heavy builds.

For work that must preserve every existing cache generation, set
`DANDRUM_CARGO_PRESERVE_GENERATIONS=1` on the managed command and its parent
verification/hook process. Admission then refuses before starting Cargo if
capacity would require automatic generation retirement; existing warm outputs
remain reusable. The default (unset or `0`) retains the normal retirement policy.
Other values fail before cache initialization. Continue checking the task's
cumulative output allowance and the full growth, scratch and reserve admission
before each producer; this setting grants no additional storage.

Interrupted commands leave an `active.json` marker and refuse further growth.
Inspect the recorded process, inherited lease and output before recovery; remove
the marker only after the producer and its children have stopped and its paths
are accounted for. Native fixture preparation uses the same refusal rule,
retains the current fixture plus the latest failed attempt's logs, and removes
superseded owned copies after successful publication. Maintained CTest consumers
hold a shared fixture lease, preventing replacement while they run. Preserve
any fixture needed as durable replay evidence separately before replacing it.

## UI design

The current [Dandrum design system](docs/design-system/README.md) includes the reviewed Das Sampler mockups, component references, tokens, SVG assets and JUCE handoff. See the [renderer-independent UI plan](openspec/changes/add-renderer-independent-plugin-ui/design.md) for the native/WebView architecture and implementation tasks.

The [Trigger standalone React shell](web/trigger/README.md) implements the supplied Trigger design with a silent mock adapter. Run `npm ci` in `web/trigger` before CTest; the `trigger-react-shell` CTest runs its type, component, unit, production-build and browser checks. Browser verification uses Chrome (`TRIGGER_CHROME` can select another executable).

## JUCE-free engine build

On Linux/WSL, the engine and its independent native ABI/service tests can be configured without
JUCE, Node.js, React assets or UI toolkits. Use CMake, a C++20 compiler and Cargo at
`$HOME/.cargo/bin/cargo`:

```bash
cmake -S . -B build/engine-only -DDANDRUM_ENGINE_ONLY=ON -DCMAKE_BUILD_TYPE=Release
cmake --build build/engine-only --parallel 2
ctest --test-dir build/engine-only --output-on-failure
```

This builds the existing Rust static library and independent C++ tests for named buses, signed
rendering, sample-offset MIDI, waveform services, meters, commands and Sound Lab. Its build
regression uses a first-party source fixture that omits JUCE, browser assets and UI toolkits,
uses a clean, exclusively leased `build/engine-only-regression/fixture-stable/`
source path with the managed shared Cargo cache. Command logs remain outside
the disposable snapshot. The existing JUCE build
separately checks that its comparison host/plugin targets and engine tests remain available.

Leave `DANDRUM_ENGINE_ONLY` disabled for the existing JUCE host/plugins. It rejects combinations
with `DANDRUM_NATIVE_ONLY`, React embedding and Slint/JIVE product options; use separate build
directories for those configurations. Mutation CTest remains separately opt-in.

This is the independent build prerequisite for [issue #24](https://github.com/DanMarshall909/dandrum/issues/24).
Replacement plugin formats, devices, parented React editors, the #23 session contract and installed
resource packaging still need their migration proofs. It does not replace the JUCE comparison product.

## Experimental JUCE-free CLAP proof

On Linux/WSL, opt in to the headless proof using the same engine build directory and cache:

```bash
cmake -S . -B build/engine-only -DDANDRUM_ENGINE_ONLY=ON -DDANDRUM_CLAP_PROOF=ON -DCMAKE_BUILD_TYPE=Release
cmake --build build/engine-only --target dandrum-clap-proof --parallel 2
ctest --test-dir build/engine-only --output-on-failure -R '^clap-(dynamic-host|build-boundary)$'
```

The exported `build/engine-only/clap/DandrumHeadlessProof.clap` contains separate experimental
TB-303 and signed stereo gain-fixture descriptors. The dynamic host tests load that binary and
prove root controls, sample offsets/order, MIDI 1 key semantics, signed audio, reset/reactivation,
independent instances, fixture-state save/load and stopped parameter flushing. The build guard repeats packaging with JUCE/browser/UI source trees
absent and checks incremental rebuilds after embedded schema/library changes. For warm
functional feedback, select only `clap-dynamic-host`; run the slower `clap-build-boundary`
at the final checkpoint. First-time Cargo dependency fetching needs network access; the exact Clack revision and
lockfile are retained. The engine and adapter use matching release profiles, while only the new
adapter's dev/test output strips debug information.

This is a rendering and fixture-state proof for [issue #24](https://github.com/DanMarshall909/dandrum/issues/24),
not a production plugin or replacement-stack selection. It opens no audio device and has no
editor. Its state extension saves schema-version-1 JSON containing the experimental instrument ID
and complete named public parameter values. Input is limited to 16 KiB; invalid state or stream
failure preserves the working controls. This format contains no Trigger authoring document,
sample assets or undo journal. MIDI 1 notes use the engine's existing key semantics; independent
CLAP note IDs/expression, MIDI 2 and per-note parameter modulation are not advertised. There
are at most 1,024 input events per block; same-offset notes must also fit the prepared engine
queue. Invalid event/layout/value input is silently rejected before admission and leaves host
processing eligible to continue; full callback allocation/I/O and platform hardening are separate
required proofs. Fractional rates reach the existing floating-point DSP runtime; integer preparation
metadata is rounded for these resource-free fixtures. Asset-rate handling remains unproved.

The experimental descriptor IDs are `org.dandrum.experimental.tb303` and
`org.dandrum.experimental.signed-gain`; they are distinct from the retained JUCE products.
These proof identities are not a stable release ABI. Parameter IDs are one-based positions in
each fixture's authored preset surface; host values target the named public root control.
All parameters are global and automatable, with no per-note or modulation flags.

| Descriptor | Parameter ID | Public alias | Root control | Range | Default |
| --- | --- | --- | --- | --- | --- |
| TB-303 | 1 | `filter.cutoff` | `filter_cutoff` | 0.02–0.9 | 0.4 |
| TB-303 | 2 | `filter.resonance` | `filter_resonance` | 0–1 | 0.65 |
| TB-303 | 3 | `filter.envelope_modulation` | `filter_envelope_modulation` | 0–1 | 0.4 |
| TB-303 | 4 | `filter.decay_ms` | `filter_decay_ms` | 50–3000 | 1000 |
| TB-303 | 5 | `accent.brightness` | `accent_brightness` | 0–0.5 | 0.12 |
| TB-303 | 6 | `amp.release_ms` | `amp_release_ms` | 5–500 | 60 |
| TB-303 | 7 | `slide.time_ms` | `slide_time_ms` | 0–500 | 60 |
| Signed gain | 1 | `fixture.level` | `level` | 0–1 | 0.5 |

Each descriptor exposes one float32 stereo main output at audio port ID 0, without an
in-place pair. Signed gain additionally exposes stereo input ID 0. TB-303 instead exposes
MIDI 1 input note-port ID 0; neither descriptor exposes an output note port.

The [progress receipt](docs/migrations/juce-replacement-progress.md) retains the pending session,
full Trigger state/assets, callback hardening, parented production React, native second OS, VST3/AU, devices and packaging
gates. The [dependency receipt](docs/migrations/juce-free-clap-dependencies.json) records exact
provenance and scope; project/distribution licence decisions remain pending. Keep the existing
JUCE products for comparison. No launchable demo or production cutover is added here.

The opt-in session-backed Trigger product builds beside the proof artifact:

```bash
npm --prefix web/trigger run build:native
cmake -S . -B build/engine-only -DDANDRUM_ENGINE_ONLY=ON -DDANDRUM_CLAP_PROOF=ON -DDANDRUM_TRIGGER_CLAP_EDITOR=ON -DDANDRUM_TRIGGER_EDITOR_BUNDLE_DIR="$PWD/web/trigger/dist-native" -DCMAKE_BUILD_TYPE=Release
cmake --build build/engine-only --target dandrum-trigger-clap-product --parallel 1
cmake --install build/engine-only --prefix /tmp/dandrum-trigger-beta --component trigger-clap
ctest --test-dir build/engine-only --output-on-failure -R '^(trigger-clap-install-contract|clap-dynamic-host|trigger-clap-dynamic-host|trigger-host-tests|trigger-editor-tests)$'
```

The `trigger-clap` install component places `DandrumTrigger.clap` and its sibling
`DandrumTrigger.resources` under `lib/clap`, with pinned dependency notices under
`share/doc/dandrum-trigger`. The package is a local beta installation proof;
project distribution licensing remains pending. Initialization resolves only the
sibling resource directory, with no checkout or cache fallback.

`DandrumTrigger.clap` adds `org.dandrum.trigger` with the Advanced Drum Kit,
23 physical host parameters and bounded portable state containing selected sample
content. Existing version-2 packaged-kit state remains readable. Trigger accepts
supported precise fractional sample rates, float32 stereo output and at most 64
input events per block;
invalid batches preserve accepted values and playback position while clearing output.
The opt-in product includes the production React editor on the selected GNU Linux
x86_64 X11 platform with WebKitGTK 2.50.4. It requires a host-owned X11 parent and
event loop plus the CLAP timer extension. The editor is fixed at1200×800; unsupported
window APIs, sizes and optional services are rejected explicitly. The default proof
artifact retains its two fixture descriptors, and plain Cargo `trigger` stays headless.

The optional Cargo `trigger-editor` feature joins native parameter reads, balanced
host-accepted gestures, nonzero-offset feedback and parameter Undo to the persistent
session. Mapping jobs survive lost acknowledgement and complete view loss; a recreated
production editor recovers the accepted result and native Undo history. Native tests
cover heartbeat/expiry, held note/gesture destruction, creation failure/retry,
continuous signed callback audio across view replacement, invalid state with the same
live editor, and two independently edited/rendering instances. These are synthetic-host
checks. Selected-sample import uses the native chooser and retains accepted content
across editor recreation. The installed native overlap case below adds real server
callbacks and native input. Named-DAW acceptance and final release audits remain
CLAP beta gates. VST3 and standalone devices are deferred to later increments.

Native initialization retains this plugin artifact and its linked native libraries
in memory until the host process exits, so framework cleanup code remains valid.
Instrument, audio, worker and view ownership still end at their respective lifecycle
boundaries; this policy does not promise per-artifact code-memory reclamation.

For native verification, configure the same build with
`-DDANDRUM_TRIGGER_EDITOR_NATIVE_X11=ON`, then run
`ctest --test-dir build/engine-only --output-on-failure -R '^trigger-clap-native-'`
in the Linux GNU/X11 session. Its shared CTest setup builds the maintained graphical
product before either private fixture preparation. Each fixture copies that explicit
product and its complete resource tree; Cargo JSON uniquely selects only the requested
test executable. Tests may modify their private sidecars. The product binding is marked
`prebuilt-product`, with source/copy hashes; only the test carries its Cargo compiler
record. Resource bindings record sorted relative-file hashes.
`trigger-clap-native-fixture/binding.json` and
`trigger-clap-parameters-fixture/binding.json` retain these separate identities.
A Cargo-test library can differ from the maintained product and is never a fallback.
Each ignored native case runs in a bounded fresh process; ordinary `cargo test` skips
these cases. This increment adds no editor demo or installed release package.

The installed overlap acceptance additionally needs a running JACK-compatible audio
server (qualified with PipeWire), `xdotool`, and an unlocked real X11 session. Configure
`-DDANDRUM_TRIGGER_NATIVE_INSTALLED_CLAP=/absolute/install/lib/clap/DandrumTrigger.clap`
and run `ctest --test-dir build/engine-only --output-on-failure -R '^trigger-clap-installed-native-overlap$'`.
This slow opt-in case opens its own editor and uses native mouse/keyboard events;
keep its window unobstructed while it runs. It connects only its own MIDI ports,
keeps two installed CLAP instances active, audits their complete render calls,
and verifies selected-sample edits and editor recreation against signed audio.
It does not change device settings or connect audio outputs to speakers. Missing
server, display, input tool or installed artifact fails explicitly. This is native
host acceptance; named-DAW and physical MIDI/DAC evidence remain separate.

## Engine Development

The headless engine core is implemented in Rust under `src/rust-engine/`. The `core` module is the frontend-independent
engine boundary; JUCE, CLI, GUI, plugin, and realtime driver code should stay outside that module.

A machine-readable patch schema lives at `schema/patch.schema.yaml`. The Rust
loader checks it before graph construction, then validates graph semantics.

Reusable defined modules can be loaded from the versioned `$LIB` standard library or a mutable `$USER_LIB` directory.
See [module library authoring and the drum voice example](docs/module-library.md).

Patch YAML can declare an external preset contract with `instrument` and `preset_surface`. `instrument.id` identifies
the compatible instrument, and `instrument.preset_schema_version` lets future incompatible public-surface changes reject
old preset files. `preset_surface.parameters` gives public names such as `kick.decay_ms` to root control ports; the ports
hold the defaults and ranges and map to module controls. `preset_surface.assets` maps public asset names to static
resource arguments.

External preset YAML files live independently from patches. A preset declares `name`, matching `instrument`, optional
`metadata`, `values` for public parameter targets, and `assets` for public asset targets. Presets cannot declare graph,
routing, render, event, script, scheduling, or feedback fields; those remain patch structure. See
`examples/patches/synthetic-808-kick.yaml` and `examples/presets/tight-808-kick.yaml`.

## Patch authoring and offline rendering

A patch is a graph definition. Its `ports` declare the host interface;
`modules` instantiate primitives or defined modules; `connections` are cables
between module ports. This two-channel patch exposes one named output bus:

```yaml
metadata: { name: Simple Tone }
ports:
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: osc.audio }
modules:
  - { id: osc, type: oscillator, static: { channels: 2, waveform: sine }, defaults: { pitch: 1.0 } }
connections: []
```

`static` supplies construction-time arguments such as channel count, waveform,
or a sample resource. `defaults` sets unconnected control input values; a
cable to that input takes precedence. Root control inputs can map to module
controls and carry public preset values. Define reusable graphs under
`module_definitions` or load a [module package](docs/module-library.md).
The [polyphonic chords example](examples/patches/polyphonic-chords.yaml) shows
an explicit `poly` region. Feedback cycles require `feedback_delay`; ordinary
effect delays do not legalize a cycle. A
cable replaces a control port's default, so a base value and its modulation are
combined by modules; the
[base and depth example](examples/patches/modulation-base-and-depth.yaml) shows
gain, pitch and a macro control done this way. The
[delayed feedback example](examples/patches/delayed-feedback.yaml) uses
`delay_samples` equal to one prepared block; the declared delay must be at
least the host's maximum block size. Its `source` root input expects a host
audio bus, and its `master` output carries the dry signal plus decaying repeats.

From the repository root, render a checked-in kernel patch with host settings
on the command line:

```bash
CARGO_TARGET_DIR="$PWD/build/rust-products" ./scripts/cargo run \
  --manifest-path src/rust-engine/Cargo.toml --bin dandrum-cli -- \
  render examples/patches/event-routing-drum-machine.yaml \
  --output /tmp/dandrum-drum-machine.wav --duration-frames 4800 \
  --sample-rate 48000 --block-size 128
```

`--duration-frames` is required. The sample rate and block size default to
48,000 Hz and 128 frames. For one `master` output, `--output` names its WAV;
additional named audio outputs get separate WAV files. A pair of mono `left`
and `right` outputs becomes one stereo WAV. The authored patch has no `render`
settings or `audio_output` module.

Rust unit tests are the default home for core behavior:

```bash
CARGO_TARGET_DIR="$PWD/build/rust-products" ./scripts/cargo test \
  --manifest-path src/rust-engine/Cargo.toml
```

For iterative sound design, render the checked-in TB-303 proof-of-concept
fixture to an audition WAV and a spectral/level trajectory:

```bash
CARGO_TARGET_DIR="$PWD/build/rust-products" ./scripts/cargo run \
  --manifest-path src/rust-engine/Cargo.toml \
  --bin dandrum-sound-workbench -- \
  render examples/sound-design/tb303-acid-poc.yaml \
  --output-wav /tmp/tb303-dandrum.wav \
  --output-metrics /tmp/tb303-dandrum.csv
```

See [the sound implementation workflow](docs/sound-implementation-workflow.md)
for analyzing external clone, software-instrument, or hardware recordings with
the same settings and promoting useful observations into regression tests.

CMake exposes the same Rust tests through CTest for CI:

The default WebView configuration requires Node.js and the sampler package's
locked dependencies because CTest runs the JavaScript checks and renders the
shared icons with React. CMake checks these dependencies before configuring
JUCE. The native-only configuration does not require Node.js or npm packages.

```bash
npm ci --prefix web/sampler
$HOME/.local/bin/cmake -S . -B build
$HOME/.local/bin/cmake --build build
ctest --test-dir build
```

## Plugin demo development

The same CMake build produces the JUCE standalone plugin at
`build/dandrum-plugin_artefacts/Standalone/Dandrum` and a VST3 bundle at
`build/dandrum-plugin_artefacts/VST3/Dandrum.vst3`. Run the standalone plugin with:

```bash
./build/dandrum-plugin_artefacts/Standalone/Dandrum
```

The shipped `Dandrum` demo opens the TB-303 patch with its embedded React panel. The separate [drum sampler VST3 example](docs/advanced-sampler.md) opens a prepared sample kit with MIDI drum pads, shared host controls, and separate host controls for each pad. `InstrumentDemoConfiguration::kick()` selects a second 808 kick patch and optional Sound Lab fixture/source through the same processor. The Web adapter chooses the fallback kick and sampler pages by instrument ID; HTML is not part of the instrument configuration. Fallback pages load `/shared-instrument-ui.js` for metadata-driven controls and playable notes. A Sound Lab-enabled page places `<!--sound-lab-panel-->`, `/*sound-lab-style*/`, and `<!--sound-lab-script-->` markers where the shared feature should appear. The editor fills those markers only while the active instrument matches the configured Sound Lab source and ID.

To build and run the native editor without Node or WebView/WebKit dependencies:

```sh
$HOME/.local/bin/cmake -S . -B build-native -DDANDRUM_NATIVE_ONLY=ON
$HOME/.local/bin/cmake --build build-native --target dandrum-native-editor-smoke-test dandrum-plugin_VST3 dandrum-sampler-plugin_VST3
ctest --test-dir build-native -R native-editor-smoke --output-on-failure
```

The native editor target currently verifies processor ownership, instrument identity and editor construction. Parameter editing and prepared sample views are subsequent UI tasks.

The `Dandrum` TB-303 plugin embeds its default patch and Sound Lab fixture, then stages them in the user's application data directory before loading, so its instrument and React panel work outside the source checkout. The sampler VST3 likewise embeds its default patch and synthetic WAV. The optional 808 kick developer demo still resolves its patch and fixture from the CMake source checkout. The executable browser, bridge, processor, and Rust checks run through `ctest --test-dir build --output-on-failure`.

## Groovebox

`./demo groovebox` opens a step sequencer with 8 tracks, 16 patterns and up to 64 steps per track. It sends MIDI, records MIDI keys and knobs, and plays each track through a chain of CLAP and VST3 plugins.

- **Program**: click a step to turn it on. Right-click it to edit that step alone: turn knobs, play its notes, or set velocity and length.
- **Record**: press REC while playing to record keys and knobs over the loop. Press REC while stopped to enter one step at a time; REST leaves a step empty.
- **Song**: `+ ADD` puts the selected pattern at the end of the song, and once more for each further press. With `FOLLOW` on, PLAY goes through the song from its first section and stops after the last. Choose a pattern while it plays to take over: that pattern starts when the current one ends, and loops. `CLEAR` empties the song.
- **Plugins**: `+ Plugin` adds an instrument or effect to the selected track. Right-click a plugin to bypass, move or remove it. `Scan plugins` finds the ones installed on this computer.
- **Knobs**: right-click a knob to learn a controller or to assign a plugin parameter.
- **MIDI**: every track sends on its own channel to the "Dandrum Groovebox" port (not on Windows) and to the output chosen in `Audio & MIDI`.
- **Keys**: space plays and stops, R records, return rests, Escape ends editing, and the letter keys play notes.
- **Pads**: `Pads` opens 16 drum pads for the selected track. Press lower on a pad for a louder hit; `-` and `+` move the pads 16 notes at a time; the keys `1234`, `qwer`, `asdf` and `zxcv` play the four rows, by their position on a US keyboard, so on another layout the letters differ. Hits are recorded as keyboard notes are. A build without a browser (`DANDRUM_NATIVE_ONLY`) has no `Pads` button.

A project is a YAML file. Numbers count from 1, and anything left out has its default, so this is a whole project:

```yaml
groovebox: 1
tempo: 124
tracks:
- track: 1
  plugins:
  - name: Dandrum Patch Player
    format: VST3
    file: /home/me/.vst3/Dandrum Patch Player.vst3
patterns:
- pattern: 1
  tracks:
  - track: 1
    steps:
    - step: 1
      notes:
      - note: 48
    - step: 5
      notes:
      - note: 55
        velocity: 90
      knobs: { 1: 110 }
```

A song is a list under `arrangement`, played when `play_arrangement` is true. This plays pattern 1 twice, then pattern 4:

```yaml
play_arrangement: true
arrangement:
- { pattern: 1, repeats: 2 }
- { pattern: 4 }
```

The pad screen is a React page (`web/groovebox`) that talks to the groovebox only through the named calls Trigger's screens make to their host, so a screen made with something else can do the same: see [the screen contract](web/groovebox/README.md).

Plugins keep their own settings in a folder beside the file, such as `beat.plugins/`. The project also remembers the selected track and pattern, the metronome and whether the song is followed. The song holds up to 64 sections of up to 64 plays each, and has no undo. Comments in a file written by hand are lost when the app saves it. Plugins run inside the app, so one that crashes takes the app with it. VST2 plugins, MIDI clock, audio tracks and latency compensation between tracks are not supported.

## Patch Player: try patches in a DAW

`Dandrum Patch Player` (instrument) and `Dandrum Patch Player FX` (effect) play any patch file. The sound is only the
YAML; the plugin connects its `ports` to the host.

```bash
$HOME/.local/bin/cmake -S . -B build/patch-player-release -DCMAKE_BUILD_TYPE=Release -DDANDRUM_NATIVE_ONLY=ON
$HOME/.local/bin/cmake --build build/patch-player-release --target dandrum-patch-player_VST3 dandrum-patch-player-fx_VST3
cp -r build/patch-player-release/dandrum-patch-player*_artefacts/Release/VST3/*.vst3 ~/.vst3/
```

1. Load the plugin. It starts with a small synth or filter effect.
2. Choose **Save as** to write that patch to a file, or **Open** for one of your own, such as those in
   `examples/patches`.
3. Edit the file in any editor. Each save reloads it. A mistake is shown and the last good version plays on.

| Port in the patch | What it can be bound to |
| --- | --- |
| `control` input | One of 32 knobs the host can automate, a MIDI CC (**Learn** binds the next one you move), pitch bend, channel pressure, or its default |
| `audio` input | Main input, sidechain or nothing |
| `audio` output | Main output, its left or right side, one of three aux outputs, or nothing |
| `control` output | A meter, and optionally a MIDI CC |
| `event` input | Receives the notes |

`default`, `min` and `max` on a control port set its range; a positive range that spans a factor of 100 or more moves
logarithmically. The host's project keeps the bindings, the knob values and a copy of the patch. Script modules cannot
play live, patches cannot send notes, and the sustain pedal is only a bindable CC.

`examples/patches/tb303.yaml` is a TB-303 fitted to recordings of a real one. Velocity 100 or more accents a note, and
overlapping notes slide. See [playing the TB-303](docs/tb303.md).

Both starter patches have `bass` and `dirt` knobs that adjust the inside of their Moog filter. See
[tuning the Moog filter](docs/filter-tuning.md).

## Products

A product is a plugin or an app of its own built from a patch. An `instrument` or an `effect` is a plugin with a title
and a plugin code of its own in a host; an `app` is a program of its own that opens the audio and MIDI devices and
shows its page as its window. A product holds no plugin, window, main or audio-device code: the processor, the
editor and the saved state are the Patch Player's, and an app's main is `src/product-app`.

```bash
./scaffold new instrument bright-keys     # or: ./scaffold new effect warm-tape, ./scaffold new app solo-box
./demo bright-keys
ctest --test-dir build -R 'product'
```

`./scaffold new` creates `products/<name>` and adds it to the build, to `./demo` and to the demo list above. It takes
`--title`, `--plugin-code` and `--description`, and `--dry-run` lists what it would write and writes nothing. It refuses
a name or plugin code already in use, and a failure part of the way through leaves the repository as it was.

`./scaffold new studio ~/Music/night-bus` makes a studio, which is no product: a folder of your own outside this
repository, holding a patch, a script and a page that the studio app plays and applies as you save them. It is a git
repository with its first version recorded. Everything in its `starter` folder is an example to delete.

- The name is lower-case words joined by hyphens, such as `bright-keys`.
- The title is what a host shows. It holds letters, digits, spaces, `.` and `-`, and starts and ends with a letter or
  digit, because it is also a file name and part of the build.
- The plugin code is four letters or digits starting with an upper-case letter, unlike every other plugin's. An app
  has none.
- The description is one line without a double quote.
- The patch is a file in the product's own folder, named with letters, digits, `.`, `_` and `-`.

| File in the product | Owner | What it is |
|---|---|---|
| `product.json` | you | The name, kind, title, description, plugin code and patch file. |
| `patch.yaml` | you | The sound. Each control input is a knob in the plugin and a parameter in a host. |
| `tests/HostTest.cpp` | you | A plugin's test: loads the built VST3 as a host does. It is the check `product-<name>-vst3`. |
| `tests/AppTest.cpp` | you | An app's test: starts the app on a test device, plays a note from its screen and from a MIDI port, and stops it. It is the check `product-<name>-app`. |
| `core/` | you | The product's own Rust, which answers the calls of `bindings.json`. An app starts with one. Its tests are the check `product-<name>-core`. |
| `README.md` | you | What the product is. |
| `bindings.json` | you | The calls and events of your own that the product's screen has. A new product has none. |
| `product.cmake` | `./scaffold` | Generated from `product.json`. |
| `generated/` | `./scaffold` | The screen bindings for the page, the host and Rust, generated from `bindings.json`. |
| `screen/src/`, `screen/tests/` | you | The product's page, in React, and its tests. |
| `screen/dist/` | you, by building | The page's built files, which the plugin embeds. `npm run build --prefix products/<name>/screen` makes them. |
| `screen/index.html`, `screen/vite.config.mjs`, `screen/public/product.js` | `./scaffold` | The page's entry file and build configuration, and what the page is told of its product. |

A product shows its page in a web view. A build without browser support (`DANDRUM_NATIVE_ONLY`) shows the Patch
Player's knobs in its place, and `./scaffold new ... --no-screen` creates a product with no page at all. The page
opens in a browser by itself with `npm run dev --prefix products/<name>/screen`; there it is a silent preview and says
so. The built files are checked in, so the check `page-builds-current` fails when a page's sources have changed since
they were built, for every product's page and for `web/groovebox`, and names the page and the command that rebuilds it.

Every screen also has Dandrum's own calls, declared in `src/juce-web/screen-bindings.json`: `noteOn`, `noteOff`,
`noteHeartbeat`, `getState`, `getControl` and `setControl`, and the event `controlChanged`. A product may not
redefine them. Generating the bindings needs Node.js. `docs/screen-bindings.md` is the reference for the
declaration, the generated files and the Rust side.

`./scaffold add` adds to a product by changing its declarations and generating again. The declarations
apart, it creates a hand-owned file where there is none and never edits one that exists.

```bash
./scaffold add call bright-keys setSwing amount:number:0..1 --returns amount:number:0..1
./scaffold add event bright-keys swingChanged amount:number:0..1
./scaffold add control bright-keys level     # a control input of the patch, drawn on the page
./scaffold add screen bright-keys            # for a product created with --no-screen
./scaffold add core bright-keys              # the product's own Rust
```

- A value is `name:boolean`, `name:integer:MIN..MAX`, `name:number:MIN..MAX` or `name:text:MAXLENGTH`.
- A call is answered, and an event raised, in the product's Rust, so the first of either gives the product its
  `core/`. Each new call has a file `core/src/calls/<call>.rs` holding the function to write and a test that fails
  until it is written; the product builds meanwhile, and the check `product-<name>-core` is red.
- `controls` in `product.json` lists the patch's control inputs that the page draws. A host is given every control
  input of the patch as a parameter whether it is listed or not.
- A name already used, a port the patch does not have (the refusal lists those it has) and a malformed value are
  refused, and nothing is changed.

The product's lines in `products/products.cmake`, `scripts/demos.json` and the demo list above are generated too.
After changing `product.json` or `bindings.json`, run `./scaffold regenerate <name>` (or `--all`). It rewrites the
generated files only, records the scaffold version in `product.json`, and gives a product made by an older scaffold
the files it lacks.
`./scaffold check` fails and names the file when a generated file is out of date or was edited by hand; the `scaffold`
check in CTest runs it.

Four products are kept in the repository. `products/starter-instrument` (a sine wave with an envelope),
`products/starter-effect` (a level control) and `products/starter-app` (the same sine wave as a program of its own)
are exactly what `./scaffold new` creates: the templates in
`scripts/scaffold-templates/` are tested through them, and `./scaffold check` fails when a template and its product
differ. `products/filter` rebuilds the stereo filter of `spikes/filter-ui` from the same patch, and its host test
asserts the output values that spike's own test asserts. It was made with `./scaffold new effect filter` and seven
`./scaffold add control` commands, which a test repeats and compares with the folder.

The generated `product.cmake` calls the build function of `cmake/DandrumProduct.cmake`:

```cmake
dandrum_add_product(NAME filter KIND effect
    TITLE "Dandrum Filter" PLUGIN_CODE Dflt PATCH patch.yaml)
dandrum_add_product_host_test(NAME filter)
```

| Argument | Meaning |
|---|---|
| `NAME` | Lower-case words joined by hyphens. It is the folder name and the build target `dandrum-product-<name>`. |
| `KIND` | `instrument` or `effect`, each a plugin with a standalone form, or `app`, a program of its own. |
| `TITLE` | The name a host shows, or the title of an app's window. |
| `PLUGIN_CODE` | Four letters or digits starting with an upper-case letter, used by no other plugin. An app takes none. |
| `PATCH` | The patch file, of any name, relative to the product's folder. |
| `SCREEN` | Optional. The folder of the product's page, whose built files are embedded and shown in a web view. |
| `CORE` | Optional. The folder of the product's own Rust crate, built and linked with the product. |

`tests/cpp/ProductHostChecks.h` holds what every plugin product's host test checks the same way, and
`tests/cpp/ProductAppChecks.h` the test device an app's test plays through. One more check,
`products-told-apart`, fails when a host could not tell two products apart by name or plugin code.

## Realtime Callback Contract

The audio and MIDI callback paths follow strict realtime-safety constraints to avoid glitching, priority inversion, or
unbounded latency.

### Audio callback (`RustEngineSource::getNextAudioBlock`)

- **No locks**: Must never acquire `engineLock` (or any mutex/critical section).
- **No I/O**: Must never access the filesystem, parse YAML, load samples, or perform network operations.
- **No console**: Must never write to `std::cout`, `std::cerr`, or any logging stream.
- **No allocation**: Must never allocate on the heap during steady-state rendering (all scratch buffers are prepared
  upfront).
- **Drains events**: Reads pending MIDI events from the lock-free SPSC queue (`pendingMidiEvents`) at the start of each
  block.
- **Renders directly**: Calls `dandrum_kernel_render` with a planar named `master` bus, using
  prepared engine state.

### MIDI callback (`MidiToRustEngine::handleIncomingMidiMessage`)

- **No locks**: Must never acquire `engineLock`.
- **No console**: Must never write to `std::cout` or `std::cerr`.
- **No I/O**: Must never access the filesystem or perform blocking operations.
- **Non-blocking submission**: Enqueues events into the lock-free SPSC `pendingMidiEvents` array.
- **Overflow reporting**: If the event queue is full, the event is silently dropped and the drop counter is incremented
  atomically.

### Patch loading / preparation (off-callback)

- **Holds `engineLock`**: Patch filesystem I/O, YAML parsing, graph construction, and asset preparation happen under the
  CriticalSection.
- **Prepares realtime state**: `prepareToPlay` prepares the legacy engine or calls
  `dandrum_kernel_prepare_file` with the sample rate, maximum block size, and
  declared named buses, allocating scratch buffers off the audio thread.
- **Engine replacement**: Old engine state remains alive (via the lock) until no callback can access it. Destruction
  under the lock ensures safe teardown.

### Bounded event handoff (C FFI)

- `dandrum_realtime_event_queue_create(capacity)` — creates a fixed-capacity queue.
- `dandrum_realtime_event_queue_note_on` / `note_off` — non-blocking submit, returns `0` (accepted) or `1` (dropped).
- `dandrum_realtime_event_queue_dropped_count` — reports total dropped events since creation.

### Kernel buses and public controls (C FFI)

`dandrum_kernel_prepare_file` binds host buses by name, direction, and channel
count. A missing root output or a mismatched width fails preparation; an
unbound root input reads silence or its declared control default. Hosts can
enumerate the prepared root interface with `dandrum_kernel_root_port_count`
and `dandrum_kernel_root_port`, and report latency with
`dandrum_kernel_total_latency_samples`. Event root ports are discoverable but
do not use planar float views.

For each render call, `dandrum_kernel_render` receives planar input and output
views. Each view's `busIndex` is its zero-based position among the matching
direction's declarations supplied at preparation; views may arrive in any
order. Render uses those prepared indices, so view names are informational and
may be null. The caller keeps channel-pointer arrays and sample buffers valid
through the call; the engine does not retain them. The JUCE demo and
plugin bind a stereo `master` output. The plugin also binds public root control
inputs and uses `dandrum_kernel_set_public_numeric_parameter_by_slot` to apply
prevalidated numeric values without allocating in the audio callback. Note
events use `dandrum_kernel_note_on_at` and `dandrum_kernel_note_off_at`.

### Reset / panic (C FFI)

When a voice slot is assigned to a new note, its filter, envelope follower, and other carried DSP state start clean;
global reverb and echo tails continue through ordinary note activity. An oscillator in a voice starts each note at its
`phase` input, or runs on across notes with `phase_mode: free`. Notes do not restart an oscillator outside a `poly`.

A host can call `dandrum_kernel_reset(instrument)` for panic, all-notes-off, or patch reload. The call
returns `true` for a live handle and clears pending notes, active voices, and effect tails. The handle
remains usable for later notes and renders. Serialize reset with rendering and MIDI calls on that handle, as for other
mutable engine FFI calls.

### Oversized block handling

If the audio callback delivers a block larger than the prepared max block size, the engine splits the render internally
into prepared-size chunks. This avoids unbounded per-callback allocation while still producing correct output.

## MIDI Input

JUCE owns MIDI device IO and forwards note events into the Rust engine.

```bash
./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo --list-midi-inputs
./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo --midi-input 0
```

The default no-argument command plays a Rust-generated test note and exits. MIDI mode stays open until Ctrl+C.

For test harnesses without a physical MIDI device, inject a synthetic JUCE MIDI note through the same MIDI handler path:

```bash
./build/dandrum-drum-machine-demo_artefacts/dandrum-drum-machine-demo --test-midi-note 60
```
