---
name: dandrum-new-product
description: Add a product to Dandrum - an instrument or effect plugin, or an app of its own - with ./scaffold, then change its sound, its page and its own Rust, and check it. Use when changing Dandrum itself by adding or extending something under products/. Not for a musician's own sounds and tracks, which use dandrum-instrument.
---

# Add a product to Dandrum

A product is a folder under `products/` that builds into a plugin (`instrument`, `effect`) or a program of its own
(`app`). It holds a patch, a page and declarations. The plugin, window, device and main code are Dandrum's.

This is a change to Dandrum. `AGENTS.md` applies in full: test first, one verified slice a commit.

## Rules

- Create and extend a product with `./scaffold`. Never copy a product folder or write `product.cmake`,
  `generated/`, `screen/index.html`, `screen/vite.config.mjs` or `screen/public/product.js` by hand: they are
  generated, and `./scaffold check` fails when they differ.
- Hand-owned files are yours: `patch.yaml`, `README.md`, `tests/`, `screen/src/`, `screen/tests/`, `core/src/`.
  The scaffold creates them once and never edits them again.
- The declarations `product.json` and `bindings.json` are yours to edit too, and `./scaffold add` rewrites them:
  their content is kept, their layout is not.
- A product's own Rust is one per program, not one per plugin instance: two instances in a host share the state in
  `core/` and its event queue. Keep in it only what is right to share, until Dandrum gives a core an instance.
- Use domain terms for names in files (`cutoff`, `decay_ms`). Follow `docs/nomenclature.md`.
- Follow plugin convention for parameters, automation, MIDI and state. Raise a departure with the owner.

## Create

```bash
./scaffold new instrument bright-keys      # a synth plugin
./scaffold new effect warm-tape            # an effect plugin
./scaffold new app solo-box                # a program with its own window, audio and MIDI
./scaffold new effect warm-tape --dry-run  # lists what it would write
```

`--title`, `--plugin-code` (plugins only) and `--description` set what is otherwise derived. `--no-screen` leaves
the page out. The command prints every file it created and changed. A refusal names the rule and changes nothing.

Then build and hear it. `./demo` configures and builds what it needs, opens the product and stays in the foreground
until its window is closed:

```bash
./demo bright-keys
```

The build does not know a new product, or a product's new core, until it is configured again. Configure and build
before running `ctest` (see "Check before you commit").

## Change the sound

Edit `products/<name>/patch.yaml` (skill `dandrum-make-a-sound`). Each `control` input under `ports` is a host
parameter. The product's test works out the starter sound sample by sample: change what it expects with the sound,
asserting known values and not only relations between renders.

## Add to it

```bash
./scaffold add control bright-keys level                              # draw a patch control on the page
./scaffold add call bright-keys setSwing amount:number:0..1 --returns amount:number:0..1
./scaffold add event bright-keys swingChanged amount:number:0..1
./scaffold add screen bright-keys                                     # if created with --no-screen
./scaffold add core bright-keys                                       # the product's own Rust
```

- A value is `name:boolean`, `name:integer:MIN..MAX`, `name:number:MIN..MAX` or `name:text:MAXLENGTH`.
- A product's first call or event needs its own Rust. `add call` and `add event` create `core/` when there is none;
  `add core` alone is for Rust you want before any call.
- `add call` writes `core/src/calls/<call>.rs` with the function to write and a test. The function is `todo!()`, so
  the test fails at first by panicking: that is the expected red. Write the test's assertion, then the function.
  Configure, then `ctest --test-dir build -R product-<name>-core --output-on-failure` builds and runs it.
- Rust raises an event with the generated `raise_<event>(<Event>Event { ... })`. It returns a `Result`: a full queue
  refuses the event, so decide what that means for the call. Never raise one from the audio callback.
  `docs/screen-bindings.md`, "The Rust side", is the reference; `generated/bindings.rs` has the exact types.
- `add call` and `add event` change `generated/bindings.mjs`, which the page is built with. Build the page again
  (the command is printed, and is under "Change the page") or `page-builds-current` fails.
- Say what a call or event of the product's own is for in the product's `README.md`.
- Editing `product.json` or `bindings.json` by hand is allowed. Run `./scaffold regenerate <name>` afterwards.

## Change the page

The page is React in `products/<name>/screen/src/`. It calls the product through `generated/bindings.mjs`: Dandrum's
own calls (`noteOn`, `noteOff`, `noteHeartbeat`, `getState`, `getControl`, `setControl`, event `controlChanged`) and
the product's.

```bash
npm ci --prefix products/<name>/screen          # once
npm run dev --prefix products/<name>/screen     # in a browser: a silent preview
npm test --prefix products/<name>/screen
npm run build --prefix products/<name>/screen   # commit the new screen/dist with the sources
```

The built files are checked in. `page-builds-current` fails until they are rebuilt after a source change.

## Check before you commit

1. `./scaffold check` passes.
2. Configure and build: `$HOME/.local/bin/cmake -S . -B build && $HOME/.local/bin/cmake --build build`.
3. `ctest --test-dir build -R 'product|scaffold|page|demo-launcher'` passes. This is the one set of checks for a
   product. Name any skipped test: the `product-<name>-webview` tests need a display and are skipped without one.
   With a display, run the program itself: `./build/dandrum-product-<name>-webview-test`. To prove a call and an
   event of the product's own in the real web view, add `--call setSwing '{"amount":0.5}' --event swingChanged`.
4. `./demo <name>` opens the product and it sounds. Close its window to stop it.
5. The product's `README.md` says what it is, and what its own calls and events are for.

## When the scaffold cannot do it

Do not work around it by editing generated files. Change the template in `scripts/scaffold-templates/` together
with its reference product (`products/starter-instrument`, `starter-effect`, `starter-app`), or the scaffold itself
with a test in `tests/python/test_scaffold.py`, and say so in the change.
