# Proposal

## Why

Starting a new plugin or app in Dandrum means copying an existing one by hand: a `juce_add_plugin` block, a target
function, a processor, a page, the page's bridge to the host, a `./demo` entry, README rows and tests. The pad screen
took four commits and a review round largely to get that wiring right, and each copy then ages on its own. The owner
asked for a generator that scaffolds a new plugin or app that uses Dandrum, with tools that do the React-to-Rust wiring
the way Trigger does it.

## What Changes

- Add a command, `./scaffold new <kind> <name>`, that creates a new product inside this repository. The kinds are
  `instrument` (a plugin that plays a patch), `effect` (a plugin that processes audio with a patch) and `app` (a
  standalone windowed app with its own screen).
- Add one Dandrum-owned build function that turns a short product declaration into the plugin or app. A generated
  product holds a patch, a screen page and short declarations. It holds no plugin-format, window or
  audio-device code, so a change to Dandrum reaches every product without regenerating it.
- Split every product into hand-owned files (the patch, the page, the Rust implementation, the declarations) and
  generated files (the build file, the bindings, the page's set-up, the registrations). `./scaffold regenerate`
  rewrites the generated files from the declarations and never touches a hand-owned one, and CTest fails when a
  generated file was edited by hand.
- Add to an existing product in the manner of Angular's `ng generate`: `./scaffold add call`, `add event`,
  `add control`, `add screen` and `add core`. Each changes the declarations and regenerates; none edits a file a
  person has written. Each product records the scaffold version that generated it, for later migrations.
- Register each generated product where the repository requires it: the build, `./demo`, the README's demo list and
  CTest. A new product builds, launches and passes its own checks before any hand edit.
- Add a binding generator. One file per product declares the calls a screen may make and the events it may receive.
  From it the generator writes the page's client, the host's names and argument checks, and the Rust entry points, and
  CTest fails when any generated file is out of date.
- Add a guard that fails when a page's built files are older than its source. Every generated product would otherwise
  inherit the gap already recorded for `web/groovebox/dist`.
- Prove the result on a plugin that already exists: rebuild the stereo filter effect of `spikes/filter-ui` as the
  product `filter`, from the same patch, and check its output against the existing plugin's known values.
- Add a skill that tells an agent how to scaffold a product and what to check afterwards, and state in
  `dandrum-instrument` that scaffolding a product is a change to Dandrum.

Nothing existing is removed or renamed. The Patch Player, the groovebox, Trigger and their pages keep working as they
do; moving them onto the build function or the binding generator is not part of this change.

## Capabilities

### New Capabilities

- `product-scaffold`: creating a new instrument, effect or app product from a name and a kind, what the created
  product contains, where it is registered, and what is refused.
- `screen-bindings`: declaring a screen's calls and events once and generating the page, host and Rust sides from that
  declaration, with a check that the generated files are current.

### Modified Capabilities

None. `demo-launcher` already requires every launchable target to be in the catalog; the scaffold meets that
requirement and does not change it.

## Impact

- New: `scaffold` at the repository root with its templates and tests; `cmake/DandrumProduct.cmake`; a `products/`
  folder for generated products; a binding generator beside `scripts/generate-sampler-commands.mjs`; a skill in
  `.agents/skills/`.
- Changed: root `CMakeLists.txt` (includes the build function and the products folder), `scripts/demos.json` and
  `README.md` (written to by the scaffold), `AGENTS.md` (the rule for adding a product), `spec-tests.map`.
- Reused, not changed in behaviour: the Patch Player processor (`src/patch-player`), the screen contract
  (`src/juce-web/NativeFunctionBootstrap.h`, `src/juce-web/ScreenNotes.h`, `web/trigger/engine/native-transport.mjs`),
  the groovebox core (`src/groovebox-core`).
- Dependencies: none new. The generator uses Python and Node, which the build already requires.
- The owner chose products inside this repository. `docs/vision.md` asks whether an agent could have built an
  instrument without changing Dandrum; a scaffolded product is a change to Dandrum. The design keeps each product in
  one folder plus registration lines so that it can move outside the repository later.
