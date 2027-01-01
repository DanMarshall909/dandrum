## Why

The owner has a song in eight patterns and no way to hear it from beginning to end without clicking each pattern in
time. A pattern chosen while playing starts when the current one ends, so a song is played by hand, and nothing
remembers the order.

## What Changes

- A project has an **arrangement**: a list of sections, each a pattern and how many times it plays.
- With **Song** on, Play starts at the first section, each section follows the one before without a gap, and playing
  stops after the last.
- Choosing a pattern while the arrangement plays hands the groovebox back to the musician: the chosen pattern starts
  when the current one ends and loops, as before.
- The panel builds the arrangement by playing: **+ Song** adds the selected pattern to the end, and pressing it again
  for the same pattern plays that section once more. The Clear menu empties it.
- The arrangement and whether Song is on are saved in the project file, so a script can write them.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `groovebox`: a new requirement, "Play an arrangement".

## Impact

- `src/groovebox-core/`: `Song` holds the arrangement; the sequencer follows it; the project format gains
  `arrangement` and `play_arrangement`; three commands and four view fields cross the C interface.
- `src/groovebox/`: two pads and a line of text on the panel.
- Not included: editing a section in the middle, moving sections, undo for the arrangement, tempo or mutes per
  section, and a loop of the whole arrangement.
