## Context

`Sequencer` plays one pattern and holds `queued`, the pattern to switch to at the end of the loop. `play_tick` makes
the switch when `tick` reaches a multiple of the pattern's length, and stops the next loop's early first step from
sounding when a switch is waiting.

## Decisions

- **Names.** "Arrangement" and "section" are the terms of sequencers and DAWs. "Chain" is taken: it is a track's
  plugins. "Song" is taken in the code (`Song` is everything a project plays), so the panel says Song and the engine,
  the file and the specs say arrangement.
- **Where it lives.** `Song::arrangement` is a `Vec<Section>` of at most `MAX_SECTIONS` (64), reserved to that size
  when a sequencer is made, so adding a section while playing does not allocate. A section is a pattern and 1 to
  `MAX_REPEATS` (64) plays.
- **Following.** The sequencer holds whether it follows, the playing section and the plays left in it. The end of a
  loop asks one function what comes next: the queued pattern, the next section, or the end. A section that plays the
  same pattern again counts down without a switch, so an early first step still plays as it does in a plain loop.
- **The end.** After the last section the sequencer stops as Stop does, with note ends at the frame of the loop's end.
- **The musician wins.** `SelectPattern` while playing turns following off, including for the playing pattern, which
  then loops. This is the one way to leave the arrangement mid-phrase without stopping.
- **Turned on while playing.** The arrangement starts from its first section when the current loop ends.
- **Stopped.** With following on, patterns are still selected and edited as before; Play starts the arrangement. An
  empty arrangement plays the selected pattern as before.

## Risks

- The arrangement has no undo. Clearing it by mistake loses it; the file on disk still has it until the next save.
