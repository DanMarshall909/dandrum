## Decisions

- **The older note returns with its own velocity.** An accent belongs to its note, so returning to a plain note ends it.
- **A repeated note counts once.** One release ends it. Counting twice would hang when a host drops a note-off, or when
  the Patch Player releases each held note once for "all notes off".
- **The list holds all 128 MIDI notes**, so it cannot overflow and needs no allocation.
