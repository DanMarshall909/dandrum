## Why

Holding one key and tapping another ended the sound when the tapped key was released. Most mono synths go back to the held
key. The owner chose that on 2026-12-30.

## What Changes

- `note_to_control` remembers every held note and returns to the newest one. It slides back with the gate open.
- **BREAKING** for patches that relied on silence there. This includes `tb303-acid.yaml` and the drums that use the
  module: their gate stays open until the last key is released.

## Capabilities

### Modified Capabilities

- `built-in-modules`: `note_to_control` returns to a held note.
- `acceptance-examples`: so does the playable TB-303.

## Impact

- `src/rust-engine/src/held_notes.rs`, new, and `docs/tb303.md`.
