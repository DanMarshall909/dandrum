## Why

A defined module's public control port carries a default, and `composite-authoring` says an instance that sets nothing
renders with it. The engine applied such defaults for the root patch only. Inside a defined module they were ignored and
the inner primitive's default was used: a `level` of 0.25 mapped to a `gain` played at 1.0. The scenario was mapped to a
test of the root case, so the gap did not show.

## What Changes

- **Changes sound**: a defined module instance renders with its public port defaults unless the instance overrides them
  or a cable feeds the port.
- When modules are nested, the default of the outermost module that exposes a port wins.
- No document in the render baseline changes. A user patch changes if it relied on an ignored default; setting the
  instance's `defaults` to the old value restores it.

## Capabilities

### Modified Capabilities

- `composite-authoring`: "Composite parameter exposure" states which default wins when modules are nested.

## Impact

- `src/rust-engine/src/kernel/flatten.rs`.
