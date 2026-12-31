# Design

## Context

See `proposal.md` for the motivation. What exists today, and shapes the approach:

- A plugin is declared with `juce_add_plugin` in the root `CMakeLists.txt` and configured by a function such as
  `dandrum_configure_patch_player` (`cmake/PatchPlayerTargets.cmake`). The Patch Player processor already plays any
  patch, exposes 32 automatable knobs bound by port name, and saves its state.
- A page reaches the host through JUCE native functions. The page-side call script is
  `src/juce-web/NativeFunctionBootstrap.h`, the page finds the host with `web/trigger/engine/native-transport.mjs`, and
  a held note is kept by a 2 s lease (`src/juce-web/ScreenNotes.h`). The groovebox pad screen is the smallest user
  (`cmake/GrooveboxTargets.cmake:37-56`, `src/groovebox/GrooveboxScreen.h`, `web/groovebox`).
- Adding one call today means hand edits in up to eight places per host: the page's engine, its silent engine, a C++
  method and its registration, a C header, a Rust `extern "C"` function, a README table and a name test. Trigger's
  call names are not checked for equality across JavaScript, C++ and Rust, and no C header is checked against its Rust
  side.
- There are three wire forms: JUCE native functions with positional arguments, the JUCE-free CLAP editor's versioned
  envelopes with error codes (`src/trigger-host/src/protocol.rs`), and Trigger v2's named parameters
  (`protocol_v3.rs`). No file is a complete source of truth for any of them.
- `scripts/generate-sampler-commands.mjs` is the house pattern for generation: one JSON file in, files for two
  languages out, and a `--check` mode run by CTest.
- Built page files are checked in (`web/groovebox/dist`) and CMake does not run the page build. Nothing fails when
  they are stale.

## Goals / Non-Goals

**Goals:**

- A product is data: a patch, a page, a binding declaration, an optional Rust core and a short declaration.
- One call or event is added by editing the declaration and writing its Rust implementation, and nothing else.
- A mistake in a template or a binding is caught by a normal `ctest` run, with a message that names the broken rule.

**Non-Goals:**

- Moving the Patch Player, the groovebox, Trigger or their pages onto the build function or the binding generator.
- Generating bindings for the JUCE-free CLAP editor path or for Trigger v2. The declaration is shaped so that an
  emitter for them can be added later.
- A sequencer inside a scaffolded app. The groovebox's sequencing lives in `src/groovebox-core` and
  `src/groovebox/GrooveboxEngine.cpp` and is not packaged for a second app; that is a separate change.
- Migrations between scaffold versions, a watch-and-reload loop, a per-product test command and a machine-readable
  listing of products. Each is a later change; only the version record they depend on is included here.
- Removing or renaming a product by command, and products outside this repository.
- New engine modules, plugin formats or page technologies. The starter page is React because the owner asked for the
  React wiring; the contract underneath stays plain calls and events, as `docs/vision.md` requires.

## Decisions

### 1. Products live in `products/<name>/`, one folder each, split into hand-owned and generated files

```
products/<name>/
  product.json        hand-owned: title, kind, plugin code, patch, screen, core
  patch.yaml          hand-owned: the sound
  bindings.json       hand-owned: the product's own calls and events (may list none)
  screen/src/         hand-owned: the React page and its tests
  core/src/           hand-owned: the Rust implementation, present for `app` and with --core
  README.md           hand-owned
  product.cmake       generated: one call to dandrum_add_product(...), and the product's test registration
  generated/          generated: bindings for the page, the host and Rust
  screen/             generated around src/: entry page, build configuration, product details
  screen/dist/        built: checked by the stale-page guard
```

`products/products.cmake` lists the product names between marker comments and is the only build file the scaffold
edits. It is included, not added as a subdirectory, so that the Patch Player's target function keeps resolving its
sources from the repository root. Pages for products live inside the product, not in `web/`, so a product is one folder plus registration lines.

*Alternative considered:* follow today's layout (`src/<name>`, `web/<name>`, a block in the root `CMakeLists.txt`). It
spreads a product over four places and makes the root file, already 1,304 lines, the thing every scaffold edits.

### 2. One build function, `dandrum_add_product`, in `cmake/DandrumProduct.cmake`

```cmake
dandrum_add_product(NAME bright-keys KIND instrument TITLE "Bright Keys"
    PLUGIN_CODE Dbrk PATCH patch.yaml SCREEN screen BINDINGS bindings.json)
```

- `instrument` and `effect` call `juce_add_plugin` (VST3, AU, Standalone) and reuse the Patch Player processor with the
  product's patch embedded as binary data and no file chooser. The 32 knobs, state saving and realtime rules are the
  Patch Player's, already specified and tested.
- `app` calls `juce_add_gui_app` with a Dandrum-owned main that opens the devices, runs the same processor and shows
  the page as its window.
- With a `SCREEN`, the editor is a WebView showing the embedded `screen/dist`. Without one, or without browser
  support, it is the Patch Player's generic editor.
- One shared C++ file serves embedded page files with their MIME types, replacing the per-host copies in
  `GrooveboxPadsWindow.cpp` and `PluginEditor.cpp` for products only.

*Alternative considered:* generate C++ per product. Rejected by the owner's choice of a thin project, and because
each copy would show plugin-format code and age separately.

As built (task 6.1, the `app` kind):

- `src/product-app/Main.cpp` is the main of every app. It makes the product's processor through the same entry as a
  plugin (`patch_player::createProduct`, `src/patch-player/ProductEntry.cpp`), gives it to
  `product_app::ProductApp`, and shows the processor's editor as the one window: the page, or the Patch Player's knobs
  in a build without a web view. A product still holds no C++ but its test.
- `ProductApp` opens the default audio output with two channels and no input, and every MIDI input present when the
  app starts. An app with no audio output still starts and shows its page. *Limits, recorded and not built:* a MIDI
  input plugged in after the app starts is not opened, there is no window for choosing devices, and nothing is saved
  between runs. A plugin's standalone form has JUCE's device window; an app would gain its own in a later change.
- An app has no plugin code: `PLUGIN_CODE` given for an app is refused by the build function and by the scaffold,
  and `product.json` of an app holds no `pluginCode`. It is launched as its own target `dandrum-product-<name>`,
  where a plugin is launched as `dandrum-product-<name>_Standalone`; the demo inventory guard checks both forms.
- An app's processor is the instrument kind, so it plays notes and has no audio input. `getState` reports the kind
  `app` so that a page can tell.
- The test `products/<name>/tests/AppTest.cpp` (check `product-<name>-app`) starts the app as the main does, with a
  device from `tests/cpp/ProductAppChecks.h` that renders a block when the test asks. It compares each sample of a
  note started by the screen's `noteOn` with the sine wave worked out without the engine, ends the note by `noteOff`
  and by the screen going quiet for the lease, presses a key on a MIDI port the test makes, and starts the app on a
  machine with no audio output. It needs no display and no page. The MIDI part is skipped, and says so, where a
  program can make no MIDI port.
- A program cannot be linked into another, so the app's code is compiled once for the program, once for its test
  and once for its web-view test. A plugin's shared code is compiled once.
- `CORE core` names the product's own Rust crate. It is built with the managed Cargo driver into the same
  `rust-products` folder as the engine, under the crate name `dandrum_product_<name>`, linked into every target that
  shows the page, and tested by the check `product-<name>-core`. An app starts with a core that has no calls; a
  plugin gains one with its first call (`./scaffold add call`).

### 3. The scaffold is a Python script with templates beside it

`./scaffold` at the root, like `./demo`, with verbs in the manner of `ng`: `new <kind> <name>`, `add`, `regenerate`,
`check`. It calls `scripts/scaffold.py` with templates in `scripts/scaffold-templates/`.
Python matches `scripts/demo_launcher.py`, which owns `scripts/demos.json`. Templates use plain `{{name}}`
substitution only: no logic in templates, so a template is readable as the file it becomes.

The script works out every file's text first, refusing before anything is written, then writes the product's files and
the shared files (`products/products.cmake`, `scripts/demos.json`, `README.md`) last. `products/products.cmake` has
marker comments; in the other two the product's line goes after the last product's line, and a file with no such line
is refused. On any failure it puts back every file it changed and removes what it added. It never runs a build or `npm
install`; the page's built files come from the template, whose only product-specific text is read from a small
generated `product.js`, so one prebuilt page serves every new product.

The plugin code is derived from the name and checked against every code in the build. When the derived code is taken
the last character becomes a digit; a code given with `--plugin-code` that is taken is a refusal, as is finding no free
code to derive.

### 4. Three reference products guard the templates

`products/starter-instrument`, `starter-effect` and, once the app kind exists, `starter-app` are scaffolded, checked
in, built and tested with everything else. `./scaffold check` renders each template with the product's declaration and
compares it byte for byte with the product, hand-owned starter files included, and covers the generated files of every
product (decision 8). `products/filter` (decision 11) differs from the effect template in its patch and test, so until
`add control` exists a test scaffolds it again and compares its declaration and generated files only. Templates
are therefore always the source of products that build, play and pass.

*Alternative considered:* build a freshly scaffolded product in a temporary tree during CTest. That is a second JUCE
build on every run. *Cost of the choice:* three more plugin or app targets in the default build.

### 5. Bindings: one JSON declaration, generated JavaScript, C++ and Rust

`bindings.json` uses named parameters and error codes, taking Trigger v2's `protocol_v3.rs` as the model:

```json
{ "schemaVersion": 1,
  "calls": [{ "name": "setSwing", "params": { "amount": { "type": "number", "min": 0, "max": 1 } },
              "result": { "amount": { "type": "number", "min": 0, "max": 1 } } }],
  "events": [{ "name": "swingChanged", "payload": { "amount": { "type": "number", "min": 0, "max": 1 } } }] }
```

`scripts/generate-screen-bindings.mjs` writes, into `generated/`:

| File | Holds |
|---|---|
| `bindings.mjs` | the page client: one function per call, subscriptions per event, the same checks as the host |
| `silent-bindings.mjs` | the stand-in for the browser preview and page tests |
| `Bindings.h` | call and event names as constants, argument parsing and checking, registration with the WebView |
| `bindings.rs` | `extern "C"` functions, one per call, each calling that call's function, and a `repr(C)` record per shape |
| `bindings_abi.h` | the C declarations of those functions and records, with size assertions matching the Rust side |

The wire stays the JUCE native-function form already in use; only its arguments become one named object. Types are
boolean, integer, number and text. Text crosses the C boundary as pointer and length into a caller-owned buffer of the
declared maximum, so no generated function allocates across the boundary. Events are a fixed-size queue filled by
Rust and drained by the host's existing UI timer, as the groovebox's change feed is; nothing is called from the audio
thread.

As built (task 4.2): the page sends one object of named values, and a call written with no argument sends an empty
one. The host checks in a fixed order (not a plain object, a name that is not declared, a declared name that is
missing, then each value in the declaration's order, type before limit), so a value with several faults gets the same
code and message from the host, the page client and the silent stand-in. A generated Rust function returns a status:
text longer than declared, text that is not UTF-8, or a panic, which it catches; the host turns each into the
`bad_result` code and goes on answering. The host also checks the result against the declaration before the page sees
it. Records are laid out for 64-bit targets, with the size and every offset asserted in both the C header and the
Rust. Two limits come from JUCE. A web view carries numbers as JSON text to 15 decimal places, so a number is
exact only to that many places, and one too near zero for a normal double comes back as zero. And JUCE reads a whole number too long for 64 bits wrongly, before the host can check it, so
a number's declared limits stay within 2^53 either side of zero: the page client then refuses any such value, and one
sent past the client reaches Rust only as some value inside the declared limits. Text may not hold a zero character
in either direction. An implementation is lent its text for the length of the call: the generated code names its
type for every lifetime, so one that asks to keep the text does not build.

As built (task 4.3): each event has a generated `raise_<event>` function in Rust. It checks the payload against the
declaration and puts the event in one queue of 256, in the order raised. A raise is refused, and its caller told
which, when the queue is full (`QueueFull`) or the payload is not as declared (`NotAsDeclared`); nothing is dropped
silently and nothing already queued is lost. The host takes events with the generated `drainEvents`, called by
`dandrum::web::ScreenEventPump` (`src/juce-web/ScreenEventPump.h`), a JUCE timer at 30 Hz that a product's editor
holds, and so on the message thread. One drain takes no more than the queue holds. Raising takes a lock and may allocate, so a core does not
raise from the audio callback; a core that must report from there keeps its own realtime-safe value and raises from
a call or a timer. A web view sends an event only while it is visible, as JUCE's `emitEventIfBrowserIsVisible`
does, so an event taken while the page is hidden is not seen: a page reads the state it needs when it is shown.
The page client checks each payload again and reports one that is not as declared with the code `bad_event`.

A product's Rust implementation is one function per call, each in its own hand-owned file,
`core/src/calls/<call>.rs`; the generated code names every such function, so a missing one fails the build. One file
per call, not one trait implementation, is what lets `./scaffold add call` (decision 9) create a file without
editing one a person has written.

Dandrum's own calls (notes, lease heartbeat, state, control values) are declared in
`src/juce-web/screen-bindings.json` and generated the same way, with the host implementing them. A product's
declaration adds to these and may not redefine them.

As built (task 4.4): the built-in calls are `noteOn`, `noteOff`, `noteHeartbeat`, `getState`, `getControl` and
`setControl`, and the event `controlChanged`. The generator's `--host-implemented` mode writes
`src/juce-web/generated/ScreenCalls.h`: a `Handler` with one method per call, taking and answering typed records,
behind the same argument checks as a Rust-backed call. `patch_player::ProductScreen` implements it for the Patch
Player processor. Decisions taken here:

- A control is a control input of the patch that a knob drives, named for its port. It is read and set as the
  knob's normalised place from 0 to 1, as hosts hold parameters, and answered with the port's own value and the text
  a host shows.
- `setControl` moves the knob through the host parameter as one whole gesture (begin, set, end) for each value, so
  the host hears of it and can record it. *Departure from convention, for the owner to confirm:* a plugin editor
  normally keeps one gesture open for the length of a drag, which touch and latch automation rely on. One gesture
  per value needs no call to end a drag that a page could fail to make; a pair of gesture calls can be added later.
- A host's own change to a control (automation, its generic editor) reaches the page as `controlChanged`. The page
  is told of every control once at first, then only of changes.
- A page's notes reach the audio callback without a lock or a queue: the message thread records what it wants of
  each of the 128 notes and the callback plays the difference at the start of its next block, on MIDI channel 1.
  A note the host also holds over MIDI is the same key, and either may end it.
- `noteOn` takes a velocity from 0.01 to 1, so that no accepted velocity is too small for MIDI; a note is ended with
  `noteOff`.
- A host may refuse a call whose values were as declared, with the code `refused` and a message, as `getControl`
  does for a control the product does not have. A Rust-backed call has no way to refuse yet.
- `noteLeaseMilliseconds` and the lease itself (`dandrum::web::NoteLease`) are in `src/juce-web/ScreenNotes.h`. The
  groovebox keeps its own note session, which also knows its on-screen keyboard.
- Every product has a `bindings.json` and its five generated files, with or without a screen or a core, so that
  there is one shape of product. The scaffold version is 2 from here; regenerating a version 1 product gives it
  the declaration and the files.

*Alternatives considered:* typed Rust enums with serde that export TypeScript (`ts-rs`, `specta`). Better when no C++
host is involved, and the likely emitter for the CLAP path later, but a product's host here is C++ and a new crate
dependency would be needed. A TypeScript contract as the source: `web/trigger/engine/contract.ts` describes the UI
adapter, not the wire, and nothing can generate C++ and Rust from it today.

### 6. A stale-page guard by content hash

A page build writes `dist/.source-hash`, the hash of the page's sources, lock file and build configuration. A CTest
check recomputes it for every product page and for `web/groovebox`. Hashes, not file times, because Git does not
keep times. This closes the gap recorded on issue #63.

As built (task 5.3): the record is JSON, `{ "hash", "sources": { path: hash } }`, with one hash for each source so
that the check can name the file that changed. A Vite plugin (`scripts/page-source-hash.mjs`) writes it, taking the
sources from the modules Vite bundled and the files the build configuration imports, so no list of sources is kept
by hand. Paths are relative to the page, which keeps the record the same for every product made from the template.

As built (tasks 5.1 and 5.2):

- The page's entry file, build configuration and product details are generated; its sources, tests, package files
  and built files are hand-owned and written once. A template is generated exactly when its first line says so.
- The built files are the same for every product. What differs is `screen/public/product.js`, generated from
  `product.json` and embedded beside them, so a new product needs no page build.
- `src/juce-web/EmbeddedPage.h` serves any JUCE binary-data namespace by file name with the MIME type of its
  ending. `ProductScreenEditor.cpp` is the one web-view editor for every product; each product compiles it with its
  own generated bindings.
- A product's page is tested three ways: its logic and its built files in a simulated browser
  (`product-<name>-screen`), and its editor in a real web view (`product-<name>-webview`, skipped without a display).
- On an effect the starter page shows no key, since an effect has no notes to play, and says so. *For the owner to
  confirm:* the spec asks every starter page to play a note.
- `./scaffold new` takes `--no-screen`.

### 7. Skill and rules

A `dandrum-new-product` skill covers running the scaffold, what to edit and what to check. `dandrum-instrument` keeps
telling an agent working for a musician to leave the repository alone, and says that a product of the musician's own
is a change to Dandrum, made by someone maintaining it. `AGENTS.md` gains the rule that a product is added with the
scaffold and never by hand.

### 8. Everything that should not change by hand is regenerated from the declarations

The owner asked that the parts which should not be edited by hand be regeneratable. The rule is: a file is generated
exactly when a person has no reason to edit it, and then `product.json` and `bindings.json` are its only inputs.

- `./scaffold regenerate <name>` and `./scaffold regenerate --all` rewrite a product's generated files and its marked
  registration lines in `products/products.cmake`, `scripts/demos.json` and `README.md`. This runs the binding
  generator too, so there is one command to remember. `./scaffold check` does the same comparison without writing and
  is the CTest entry; it replaces a separate check per generator.
- Creating a product is writing its hand-owned starter files once and then running the same regeneration. There is
  one code path for generated files, so a new product and a regenerated one cannot differ.
- Every generated file begins with a line naming the command and its inputs, in the form
  `scripts/generate-sampler-commands.mjs` uses. Regeneration overwrites a path only when the file there carries that
  line or is absent; anything else is a refusal. A file format that cannot hold a comment, such as `package.json`,
  is hand-owned.
- Generated files stay checked in. A reader, a review and a build without Node all see them, and the check keeps
  them honest.
- A change to a template reaches every product with `./scaffold regenerate --all`. With the build function this
  makes two routes for a Dandrum change to reach products, and neither needs a hand edit.
- The name and the kind are a product's identity. Changing either is not regeneration and is refused with that
  explanation.

*Alternative considered:* generate at build time into the build folder and check nothing in. It removes the stale
state entirely, but the pages are built outside CMake and need the generated client on disk, and the repository
already checks in generated files with a `--check`.

### 9. Adding to a product, in the manner of `ng generate`

The owner's model is Angular's `ng` tool. Creating a product is the `ng new` half; this is the `ng generate` half.

```
./scaffold add call <product> setSwing amount:number:0..1 --returns amount:number:0..1
./scaffold add event <product> swingChanged amount:number:0..1
./scaffold add control <product> cutoff
./scaffold add screen <product>
./scaffold add core <product>
```

- Each edits `product.json` or `bindings.json`, then runs the regeneration of decision 8. `ng generate` rewrote
  hand-written files such as `app.module.ts`, and that was its fragile part; here an existing hand-owned file is
  never edited, the two declarations apart.
- `add call` creates `core/src/calls/<call>.rs` holding a function that does not compile until it is written, and a
  failing test beside it, so the next step is in front of the person and TDD starts red.
- `add control` checks the port against the patch and adds it to `product.json`. (As first written this said the
  build function binds it to a knob; as built, below, every control input is a knob already and the list is what
  the page draws.) The starter page draws its controls from the generated product details, so a new
  control appears without a change to the page's sources. A page that has been redesigned by hand reads the same
  details and decides for itself.
- The declarations stay small text files, so everything `add` does can also be done by editing them and running
  `./scaffold regenerate`. The commands are a convenience and a check, not the only way in.

As built (tasks 7.3 to 7.5):

- A value is written `name:boolean`, `name:integer:MIN..MAX`, `name:number:MIN..MAX` or `name:text:MAXLENGTH`.
- A new call's file compiles: its function and its test both stop at `todo!`. The product therefore still builds,
  a call made before it is written fails and the page is told so, and the test is red. *Departure from the text above*, which had the file not compile: a file that does not compile
  stops the default build of everything, and the failing test already puts the next step in front of the person.
  The generator writes the starting point (`--starters`), so the Rust names are worked out in one place.
- `add event` and `add call` give a product its `core/` when it has none, since Rust raises an event and answers a
  call. Regenerating refuses a product whose `bindings.json` declares either and which has no core, and names
  `./scaffold add core`; with a core it creates the file of any call that has none.
- `controls` in `product.json` lists the control inputs the page draws. Every control input of the patch is a host
  parameter already, because the Patch Player binds each to a knob by port name; the list does not change what a
  host sees. Each listed name is checked against the patch on every regeneration and check, so a port removed from
  the patch is named. *For the owner to confirm:* whether an unlisted control input should be hidden from a host.
- The patch's control inputs are read with PyYAML, which the scaffold now needs for `add control` and for a product
  that lists controls.
- `products/filter` has a page and lists its seven controls. The commands that make it are `./scaffold new effect
  filter --title "Dandrum Filter" --plugin-code Dflt --description "..."`, the filter's own `patch.yaml` in place of
  the starter's, and `./scaffold add control filter <port>` for `hp_frequency`, `hp_q`, `bell_frequency`, `bell_q`,
  `bell_gain`, `lp_frequency` and `lp_q`. The test `test_scaffolding_the_filter_again_reproduces_its_declaration_and_generated_files`
  runs them in a temporary tree and compares the declaration, the generated files and the page byte for byte.

### 10. A version in every product

`product.json` carries `scaffoldVersion`, written on creation and on every regeneration. It costs one field now and
is what a later `./scaffold update`, with a migration per version in the manner of `ng update`, will need in order to
know where a product starts from. Migrations themselves are not part of this change; until one exists, a product
recorded with a newer version than the tool is refused, and an older one is simply regenerated.

### 11. The first product rebuilds an existing plugin

The owner suggested testing the scaffold by rebuilding a simple plugin that exists. The stereo filter effect of
`spikes/filter-ui` is the one: its sound is a patch (`spikes/filter-ui/filter.yaml`, high-pass, bell and low-pass
with seven controls), it has its own hand-written processor of about 380 lines, and its tests already hold signed
stereo output values.

- `products/filter` is the first effect product, built by hand on the build function in group 2 from the same patch.
  Its tests assert the spike's known signed output values, so the product is checked against an independent
  implementation and not only against itself. It takes the place of a generic `starter-effect` as the reference
  effect.
- When the scaffold exists, `./scaffold new effect filter` followed by `./scaffold add control` for the seven controls
  must reproduce `products/filter`'s generated files exactly. That is the scaffold's proof on a real product.
- The spike keeps its nine host parameters, bypass handling and native editors. The product has the seven controls of
  the patch and Dandrum's generic editor or starter page. The comparison is of sound, title, plugin code, state and
  parameters by name; it is not a claim that the product replaces the spike, and the spike is not removed.

### 12. Order of work: the scaffold for plugins comes before bindings and apps

With the owner's agreement the scaffold command is built as soon as two plugin products exist by hand, before screen
bindings and the app kind. `./scaffold new instrument|effect` is useful on its own, and its templates are proved
against two products that build and pass before generated binding files are added to them. Bindings, the starter
page and the app kind then extend templates that already have a byte-for-byte check.

## Risks / Trade-offs

- [Products inside the repository cut against "an agent builds without changing Dandrum"] → Recorded in the proposal
  as the owner's choice. A product is one folder plus marked registration lines, so moving products outside later
  changes where the folder is, not what is in it.
- [Three reference products lengthen the default build] → They share the Patch Player's objects through one static
  library; measure the added build time in task 2.5 and report it before the group is closed.
- [The Patch Player's 32 fixed knobs become every product's parameter list] → Accepted for the first version; it is
  the host convention the Patch Player already follows, and parameter names come from the patch's ports.
- [A C record that disagrees with its Rust side corrupts memory silently] → Both are generated from one declaration,
  and the generated header asserts each record's size and field offsets against constants the Rust side exports.
- [A second binding form beside Trigger's three] → The wire is the existing native-function form, not a new one.
  Trigger is left alone here; migrating it is its own change once products have proved the generator.
- [A prebuilt page in the templates can itself go stale] → The stale-page guard covers the template page too.
- [A person edits a generated file and loses the edit on regeneration] → The first line says not to, the check
  fails on the next `ctest`, and the fix it prints is the regenerate command. A need to edit a generated file is a
  sign that the declaration is missing a field.
- [The scaffold edits `README.md` and `scripts/demos.json`] → Only a product's own line, found by its name or placed
  after the last product's line, with a check that such a place exists before anything is written.

## Review leftovers

The non-blocking items from the reviews of earlier slices, and what became of each.

Fixed, each with a test:

- The specs and this design said a number is exact to "15 significant digits"; JUCE's JSON carries 15 decimal
  places, and every text now says so.
- Scaffold: a description with a control character, a carriage return or half a surrogate pair is refused; a title,
  plugin code or patch equal to an argument name of `dandrum_add_product` is refused; a declared patch that does not
  exist is refused; the README states the rules for a title and a patch; the notes at the head of
  `cmake/DandrumProduct.cmake` describe the function as it is.
- Bindings: a declaration nested too deeply is refused by name in place of the reader's own `RangeError`; the
  exported `validate` holds the built-in declaration to the same rules; a key beside `schemaVersion`, `calls` and
  `events` is refused; the command printed after "Run:" quotes a path so that a shell takes it as written.

Accepted, not changed:

- A call or event named by the empty text, sent past the generated client to the test host, is answered
  `unknown_call`. The generated client cannot send it, a declaration cannot declare it, and JUCE cannot register a
  native function under an empty identifier, so no page can reach that path in a product.

## Measured and proven at the end

**Build time (task 7.6).** One run on 2026-12-31, in a fresh build folder, `-j 8`, same machine and session:
configure 65 s; the default build without the products (61 targets) 668 s; the four products then added 213 s
(29 targets: each product's plugin or app, its tests and, for a page, its embedded files), giving 881 s in all.
The products add about a third to a build from nothing. Each plugin product compiles JUCE's modules again for
itself, which is most of that time; an incremental build after a change to one product rebuilds that product only.

**A call and an event of a product's own, for each kind.** An instrument, an effect and an app were scaffolded, each
given `setSwing` and `swingChanged` with `./scaffold add`, and the call written in Rust. Each built, passed its core,
screen and host or app test, and in a real JUCE web view (`dandrum-product-<name>-webview-test --call setSwing
'{"amount":0.5}' --event swingChanged`) the page's call was answered `{"amount": 0.5}` by the product's Rust and the
page heard `swingChanged {"amount": 0.5}`. Each opened a window under its own title. The three products were removed
afterwards; the reference products keep no call of their own.

**The skill (task 8.1).** An agent given only the `dandrum-new-product` skill scaffolded the instrument above, added
its call and event test first, built it, passed its checks and launched it. What it had to work out for itself was
then written into the skill; the one fault that a correct reading of the skill still ran into, a stale page after
`add call`, is now said by the scaffold itself when it happens.

**Known limit: a core is one per program.** The generated Rust keeps one event queue, and a core keeps its state in
statics, so two instances of one plugin in a host share both: an event raised for one instance's call is taken by
whichever instance's editor looks first. This departs from the plugin convention of state per instance. No shipped
product is affected, because the reference products and the filter declare no call or event of their own. It is
said in the skill, and is *for the owner to decide*: give each call and drain an instance handle before a product
with a core is shipped as a plugin. An app has one instance and is not affected.

**Accepted from the completion review.** A control the page sets comes back to it as `controlChanged`, as the
reference says. The starter page shows every such event, so during a fast drag it can show the value of a moment
before until the next reply; a page that minds takes its own value while dragging. `./scaffold add` rewrites the two declarations in the
scaffold's layout. The effect's starter page has no key to play, since an effect makes no sound of its own: the
requirement's "plays a note" holds for the instrument and the app, *for the owner to confirm or reword*.
"Launching a new product" is proven by the launcher's own tests, the catalogue entry the scaffold writes, and a run
of `./demo` by hand for each kind; no automated test opens a window through `./demo`.

**A build without a browser, with pages declared.** Configured with `-DDANDRUM_NATIVE_ONLY=ON` in a fresh folder,
the starter instrument (VST3, standalone and host test) and the starter app (program and app test) built with
`JUCE_WEB_BROWSER=0` and no page editor compiled; `product-starter-instrument-vst3`, `product-starter-app-core` and
`product-starter-app-app` passed, and the app opened its window with Dandrum's generic controls.

**Known limit.** A product stopped by a signal leaves JUCE's web view helper process behind on Linux. Closing the
window does not. This is JUCE's, and is the same for the groovebox.

**Completion review and the final run (group 9).** Independent reviews recorded PASS on `06977e66`, on `47483a2f`
and on `1a642939`, each with no blocking finding; the non-blocking findings of the first two were fixed in the
commit that followed or are recorded above. On `1a642939` the full `ctest --test-dir build` passed 139 of 139. Twelve
tests were skipped for want of a display: the four `product-*-webview` tests, `web-knob-parity`,
`web-waveform-parity`, `web-live-renderer`, `web-live-stalled-replies`, `web-spectral-parity`, `tb303-react-layout`,
`tb303-web-runtime` and `sampler-web-runtime`. The four product web view tests were then run under a display and
passed. `1a642939` was pushed to `main`.

## Open Questions

- Whether `app` should later gain the groovebox's sequencer as a block. It does not change this plan: it needs the
  sequencer packaged first.
- Which of AU and CLAP a product builds beyond VST3 and Standalone on each platform. The build function takes the
  format list from one place, so this is a one-line change.
