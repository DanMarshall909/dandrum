## Decisions

1. **The offset is a field of the event.** Existing scripts that pass an event on become correct without an edit, and a
   script moves an event by changing the field. It is named `offset`, the usual MIDI term in plugin APIs.
2. **An offset outside the block is clamped.** The alternatives are to drop the event, which loses a note-off, or to
   hold it for a later block, which would need a queue that outlives the call.
3. **An `offset` that is not an integer discards the event**, as a wrongly typed `note` or `velocity` already does.
4. **Events are sorted by offset on the way in and out**, keeping the order of events on the same frame. Event consumers
   walk a block once and expect time order.

5. **"Block" means the frames of one call.** A patch with `poly` splits blocks at each note it receives, so a script that
   delays an event there is limited by the next note. Hiding the split would need events held across calls.

Control outputs still hold one value per block.
