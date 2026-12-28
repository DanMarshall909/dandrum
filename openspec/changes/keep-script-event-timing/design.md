## Decisions

1. **The offset is a field of the event.** Existing scripts that pass an event on become correct without an edit, and a
   script moves an event by changing the field. It is named `offset`, the usual MIDI term in plugin APIs.
2. **An offset outside the block is clamped.** The alternatives are to drop the event, which loses a note-off, or to
   hold it for a later block, which would need a queue that outlives the call.
3. **An `offset` that is not an integer discards the event**, as a wrongly typed `note` or `velocity` already does.
4. **Input events are sorted by offset**, keeping the order of events on the same frame, so that a script can rely on
   time order. The limit of 256 input events therefore drops the latest ones. Emitted events need no sorting: every
   consumer looks up the events of the frame it is at.
5. **`poly` renders up to each incoming note before applying it.** A note resets its voice and sets the voice's pitch and
   velocity for everything rendered afterwards. The engine already splits a block at MIDI notes for that reason, so
   until now `poly` only met notes at the start of a block. A scripted note can be anywhere in it.
6. **"Block" means the frames of one call.** A patch with `poly` splits blocks at each MIDI note, so a script that
   delays an event there is limited by the next one. Hiding the split would need events held across calls.

Control outputs still hold one value per block.
