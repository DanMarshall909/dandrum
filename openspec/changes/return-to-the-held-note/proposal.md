## Why

Holding one key and tapping another ended the sound when the tapped key was released. Most mono synths go back to the held
key. The owner chose that on 2026-12-30.

## What Changes

- `note_to_control` remembers every held note and returns to the newest one. It slides back with the gate open.
- **BREAKING** for patches that relied on silence there. Of the checked-in patches only `tb303.yaml` and `tb303-acid.yaml`
  change. The drums use the module inside a `poly`, where each copy hears one note, and they render as before.

## Capabilities

### Modified Capabilities

- `built-in-modules`: `note_to_control` returns to a held note.
- `acceptance-examples`: so does the playable TB-303.

## Impact

- `src/rust-engine/src/held_notes.rs`, new, and `docs/tb303.md`.
