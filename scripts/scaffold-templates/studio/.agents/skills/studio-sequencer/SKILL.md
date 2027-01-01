---
name: studio-sequencer
description: Build a sequencer in a Dandrum studio - step rows, loops, swing, song order, filter sweeps and controller lights that follow the step. Use when writing or changing what a studio's script plays.
---

# A step sequencer, in parts

`example/` is a whole studio laid out as this one is. Copy the parts you need, or all of it into a new studio:

```bash
cp -r .agents/skills/studio-sequencer/example/. .   # replaces studio.yaml, the script and the page: look first
rm -r starter
```

Then give the studio its own title back in `studio.yaml`, in both places. Delete what you do not use: `song-order.ts` is
there to copy and the example's `main.ts` does without it.

| File | What it does |
|---|---|
| `script/loop.ts` | repeats a pattern, and gives each event to exactly one span |
| `script/steps.ts` | turns `x...X...` into beats and velocities |
| `script/swing.ts` | plays every second step late |
| `script/song-order.ts` | lays sections end to end |
| `script/lights.ts` | messages that light the playing step's pad, with the pads of some common controllers |
| `script/main.ts` | puts them together, with songs kept in files and requests from the page |
| `pages/main/main.tsx` | sixteen steps for each row, Play, Stop and tempo |
| `patches/` | drums with one voice for each note, and a bass whose `cutoff` sweeps |

## The way to think

A pattern is a plain list of events counted from beat 0. Change the list with ordinary functions, and let `loop` place
it in the span:

```ts
span: span => loop(span, 4, swing(steps('x...x...'), 60).map(hit => ({ ...hit, track: 'drums', note: 36, length: 0.2 })))
```

- Make the pattern first, swing it, and loop it last. Never filter or count by hand.
- Patterns of different lengths are different calls of `loop`: seven steps against sixteen needs nothing more.
- For chance, draw the numbers when the pattern is made and keep them. A `random()` in the span hook gives another
  pattern each time the host asks again.
- For a song order, `const song = songOrder([{ pattern: verse, length: 4, times: 8 }, { pattern: chorus, length: 4, times: 4 }])`
  and then `loop(span, song.length, song.pattern)`.
- A sweep that opens over four bars and snaps shut is a jump and a ramp on the same beat. The ramp starts from the jump:
  `[{ track, control, beat: 0, value: 0.3 }, { track, control, beat: 0, value: 0.75, length: 16 }]`, looped over 16.
- After a change, `retake(0)`.
- A beat is a quarter note, and a sixteenth is 0.25.
