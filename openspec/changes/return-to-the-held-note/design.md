## Decisions

- **The older note returns with its own velocity.** An accent belongs to its note, so returning to a plain note ends it.
- **A repeated note counts once.** One release ends it. Counting twice would hang when a host drops a note-off, or when
  the Patch Player releases each held note once for "all notes off".
- **A lost note-off comes back.** If a host drops one, each later release returns to that note until it is played again,
  or the host sends all notes off. Other mono synths that return to a held note do the same.
- **The list holds all 128 MIDI notes**, so it cannot overflow and needs no allocation.
