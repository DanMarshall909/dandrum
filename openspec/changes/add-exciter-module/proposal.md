## Why

An equaliser can only raise treble that is already there. Dull samples need new treble made from the sound itself, which
is what an exciter does. The owner asked for one on 2026-12-29.

## What Changes

- The standard library gains `$LIB/1.0.0/exciter/exciter.yaml`, a defined module made of existing primitives: a highpass,
  the saturator, a second highpass and a mix with the untouched sound.
- `examples/patches/module-exciter.yaml` uses it as an effect.
- The seed zip changes, so hosts extract `1.0.0` again. The packages already in it are unchanged.

A primitive is not needed: the parts exist and the graph is easy to express in YAML. The saturator's bias adds an offset
that would click at the start, so the module subtracts the same offset.

The saturator is not oversampled. Harmonics above half the sample rate fold back: a 7 kHz tone at -12 dBFS gets a tone at
13 kHz at -45 dBFS. Oversampling belongs in the saturator, where every patch would gain, and is not part of this change.

## Capabilities

### New Capabilities

- `exciter-module`: the module's settings and what it does to a sound.

## Impact

- `src/rust-engine/module-library`, `docs/module-library.md`, `examples/patches`. Depends on
  `apply-defined-module-port-defaults` for the module's own settings to apply.
