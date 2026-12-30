---
name: dandrum-set-up
description: Get from a fresh clone of Dandrum to a first sound, and to the apps a musician plays. Use before any other Dandrum instrument skill, or when a Dandrum command is missing or fails to build.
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

## If something fails

Report the command and its output to the musician. Do not edit Dandrum to get past it. A missing header such as
`X11/Xlib.h` means the Linux packages are not installed.
