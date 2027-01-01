---
name: dandrum-set-up
description: Get from a fresh clone of Dandrum to a first sound, to a studio of the musician's own, and to the apps a musician plays. Use before any other Dandrum instrument skill, or when a Dandrum command is missing or fails to build.
---

# Set up Dandrum

Run the build commands from the repository root. Use `./scripts/cargo` in place of `cargo`, with the subcommand
first. Once built, the tools work from any folder by their full path, so the musician's work can live elsewhere.

## 1. Sound to a file: Rust only

This needs Rust 1.96 and nothing else. Build the two tools once:

```bash
export CARGO_TARGET_DIR="$PWD/build/rust-products"
./scripts/cargo build --manifest-path src/rust-engine/Cargo.toml --bin dandrum-cli --bin dandrum-sound-workbench
```

They land in `build/rust-products/debug/`. If they are already there, skip the build. Prove the set-up with a render:

```bash
build/rust-products/debug/dandrum-cli render examples/patches/event-routing-drum-machine.yaml \
  --output /tmp/first-sound.wav --duration-frames 48000
```

`render: ok` and a WAV that is not silent mean the engine works. `render` plays one short middle C (note 60), which
is enough to prove a patch loads; a drum kit that has no drum on note 60 renders silence and still says `ok`. To hear your own notes, use the fixture in `dandrum-make-a-sound`.

## 2. The apps: playing live

The apps need CMake, a C++20 compiler and the Linux packages listed under "First Sound" in `README.md`. The first
build takes a long time. Ask the musician before starting it, and never run two builds at once.

```bash
./demo                 # lists what can be launched
./demo patch-player    # plays one patch from a MIDI keyboard; reloads the file on every save
./demo groovebox       # tracks, patterns, steps and plugin chains
```

The groovebox plays a patch through the Patch Player plugin. Install both plugins once:

```bash
cmake -S . -B build/patch-player-release -DCMAKE_BUILD_TYPE=Release -DDANDRUM_NATIVE_ONLY=ON
cmake --build build/patch-player-release --target dandrum-patch-player_VST3 dandrum-patch-player-fx_VST3
cp -r build/patch-player-release/dandrum-patch-player*_artefacts/Release/VST3/*.vst3 ~/.vst3/
```

If `~/.vst3/Dandrum Patch Player.vst3` exists, this is done.

## 3. A studio: an instrument of the musician's own

A studio needs git, Node and its packages, and a sound card. The host says which are there. It is built once; ask the
musician before that, as it takes a long time.

1. See whether the host is built: `./demo --built studio -- check`. If it says "not built", look at what building needs:
   `cmake --version` (on Linux also `$HOME/.local/bin/cmake`), `cargo --version`, `git --version`, `node --version`
   (18 or later), and the Linux packages of `README.md`. Tell the musician what is missing, and install it when they
   agree. Then build the host and run the check:

   ```bash
   npm ci --prefix web/sampler && npm ci --prefix web/studio-runtime
   ./demo studio -- check
   ```

2. Read the check. Each line begins with `found`, `MISSING` or `warning`. Under each `MISSING` is what puts it right.
   Show the musician those lines, and run a command only when they say yes, as it changes their computer. `sudo` asks
   for a password, so let them run that one. Run the check again until nothing is `MISSING`. Some steps work before
   that: without Node (18 or later) a studio can be made, and neither rendered nor opened; without a sound card it can
   be rendered, and not heard.
3. Make the studio. Ask for its name, and where it should be if not in `~/Music/Dandrum/studios/<name>`:

   ```bash
   ./scaffold new studio ~/Music/Dandrum/studios/<name> --title "<Title>"
   ```

4. Prove it with its test sound: `./demo --built studio -- render <path> --bars 2`. In `render/figures.json` the `peak` of
   the mix is above 0.
5. Ask the musician to open it with `./demo --built studio -- <path>` and press Play. They should hear a short note with
   an echo. From here on follow the `AGENTS.md` in the studio.

## If something fails

Report the command and its output to the musician. Do not edit Dandrum to get past it. A missing header such as
`X11/Xlib.h` means the Linux packages are not installed.
