# This studio

A musician's own instrument, played by Dandrum's studio host. You change it by editing files here. The host applies
each file as it is saved, without stopping the music. Nothing is compiled. This guide is the musician's to change.

Ask of every choice: how does this empower the musician to create what they're after?

## The folder

| Path | What it is |
|---|---|
| `studio.yaml` | the title, script, tracks, windows and bindings |
| `patches/*.yaml` | the sounds, one patch for each track |
| `script/main.ts` | what plays and when, as hooks. It may import other files |
| `pages/<name>/main.tsx` | what a window shows, in React. React is there; there is nothing to install |
| `songs/<name>/*.yaml` | one folder for each song, holding only data |
| `data/*.yaml` | data that is the same for every song |
| `starter/` | an example. To remove it, delete the folder and the three lines that say "the example" |
| `log/`, `render/`, `tsconfig.json`, `.dandrum` | written by Dandrum and not part of the studio |

`.dandrum` holds the path of Dandrum on this computer. If it is missing, ask the musician where Dandrum is. Change
nothing in there. The commands below need it: `DANDRUM="$(cat .dandrum)"`.

## Where a thing belongs

1. **What must answer a hand at once** is a binding in `studio.yaml`: a key, a pad, a knob.
2. **What is planned** is the script: patterns, song order, files, what a page shows. It is asked a quarter of a
   second ahead, so a change is heard that much later.
3. **What a person sees** is a page. It shows what the host and the script hold and keeps nothing of the music itself.
4. **The sound** is a patch.

## `studio.yaml`

```yaml
studio: 1
title: Night Bus
script: script/main.ts
live: bass                    # the track that MIDI keys and pads play. Leave it out if pads are only for lights
tracks:
  - { name: bass, patch: patches/bass.yaml, level: 0.8 }
windows:
  - { page: main, title: Night Bus }
bindings:
  - { from: { control: 74 }, through: [{ curve: 2 }, { range: [0.2, 0.9] }], to: { track: bass, control: cutoff } }
  - { from: { note: 36, channel: 10 }, through: toggle, to: { mute: bass }, when: bar }
```

| Part | What there is |
|---|---|
| `from` | `{ control: 74 }`, `{ note: 36 }`, `{ keys: [36, 51] }`; add `channel: 1` to take it from one channel alone |
| `through` | `toggle`, `hold`, `{ curve: 2 }`, `{ script: shapes/square.rhai }`, and last `{ range: [200, 8000] }` or `{ steps: 4 }` |
| `to` | `{ track: bass, control: cutoff }`, `{ track: bass, note: 36 }`, `{ level: bass }`, `{ mute: bass }`, `{ value: name }`, `play`, `stop`, `tempo` |
| `when` | `now`, `beat`, `bar` |

Without a `range` a control moves over all of its own `min` to `max`. The name of a control that the patch does not
have is refused, with those it has.

A control of a track is a `control` input under `ports` in its patch. `{ value: name }` gives the script a number of
its own, through the `value` hook and `host().values`.

## The script

`script/main.ts` ends with `export default studio({ … })`. Every hook may be left out.

| Hook | When it is called |
|---|---|
| `span({ from, to })` | for the events of a stretch of beats; see the rules below |
| `start()`, `stop()` | Play and Stop |
| `requests: { name(value) }` | a page asked for `name`; it is given what you return |
| `midi({ input, bytes })` | a message came from a MIDI input. The live track plays keys without this |
| `value(name, value)` | a binding moved a value of the script |
| `song(name)` | another song was opened: read its data here |
| `data(name, data)` | a data file was edited by something else, such as you |
| `devices(devices)` | an audio or MIDI device came or went |

An event is one of:

```ts
{ track: 'bass', beat: 4, note: 36, velocity: 0.8, length: 0.5 }      // velocity from 0 to 1, length in beats
{ track: 'bass', beat: 4, control: 'cutoff', value: 0.7, length: 4 }  // a ramp over length, or a jump without it
{ output: 'Launchpad Mini', beat: 4, bytes: [0x90, 36, 127] }         // a MIDI message to a device
```

A jump and a ramp may share a beat: the ramp then starts from the jump's value.

From `@dandrum/studio` the script imports `studio` and these:

- `host()`: what the host holds: `transport`, `tracks`, `values`, `song`, `songs`, `windows` and `devices`. Use it in
  hooks and not as the script loads.
- `publish(state)`: shows plain data to every page.
- `readData('steps')`, `writeData('steps', value)`: a file of the open song. `'data/settings'` is one for every song.
- `openSong(name)`, `newSong(name)`.
- `play()`, `stop()`, `setTempo(bpm)`, `setLevel(track, level)`, `setControl(track, control, value)`.
- `retake(fromBeat, track?)`: takes back what you answered from a beat on and asks you again. Call `retake(0)` after
  every change to what should play.
- `sendMidi(output, bytes)`: sends a message at once. `openWindow(page)`.
- `save(message)`: makes a version, as below. From a pad or a button the message may be left out.
- `random()`: use it and never `Math.random`, so that a render is the same each time. `apiVersion`.

Rules that keep a span hook right:

- **Answer from the beats alone.** Spans have any length and do not start on whole beats. Never count calls and never
  keep "the next step" in a variable.
- **Give only events with `from <= beat < to`.** Others are left out, and the log says so. Do not write out a pattern
  for the span: work it out once from beat 0 and place it with `loop` of the skill below.
- A hook must answer within two seconds. One that hangs is stopped and the script starts again.
- State that matters is in data files. Saving the script starts it again, and its variables begin anew.

## The page

`pages/main/main.tsx` imports from `@dandrum/studio/page`. `useStudio<State>()` gives `{ script, host }`: what the
script published, and the same as `host()`. `request('name', value)` calls the script and gives a promise of its
answer. `play`, `stop`, `setTempo`, `setLevel`, `setControl`, `openSong`, `newSong`, `save` and `openWindow` are there too. A
closed window changes nothing, so keep no music in it.

## Worked example

[`.agents/skills/studio-sequencer/SKILL.md`](.agents/skills/studio-sequencer/SKILL.md) is a whole step sequencer with
drums, bass, a page, a filter sweep and lights, in small files to copy. Read it before you write a pattern, a loop,
swing, a song order or lights.

## Sounds

A patch is modules joined by cables. Start from one that is near: `starter/patch.yaml`, those of the example, or
`$DANDRUM/examples/patches/`. How to write one is in `$DANDRUM/.agents/skills/dandrum-make-a-sound/SKILL.md`. Give each
knob a `control` input under `ports`, with `min` and `max`.

A pad that plays a chord, or a shape for a knob, is an engine script in Rhai: `$DANDRUM/docs/script-modules.md`. Bring
notes to one with a `midi_input` module, as `patches/drums.yaml` of the example does, and not through a root port.

## Check what you changed

You cannot hear it, so measure it. This plays the studio with no sound card, as the musician would hear it:

```bash
"$DANDRUM/demo" --built studio -- render "$PWD" --bars 4
```

It fails with the file and line of a mistake. Render past the end of the longest loop, so that you see it begin again.
`render/` then holds:

- `events.json`: every event with its `beat` and its `frame` at 48,000 Hz. Look here first: is each where it should be?
  Its `kind` is `note`, `noteEnd`, `control` (with `rampFrames` for a ramp) or `midi`.
- `figures.json`: the `peak` of the mix and of each track, and `level` and `brightness` every 50 ms. A level of 0 where
  a note plays means a patch is not wired. Brightness is the middle of the sound's energy in Hz: compare one moment with
  another, as what is right depends on the sound. Keep the peak of the mix under 1.
- `mix.wav` and a `track-<name>.wav` for each track.

A render writes no data files and sends no MIDI. It lists what would be sent, and has no devices but those you name, so
add `--midi-output "Launchpad Mini"` to see the lights of a controller whose name has that in it.

Nothing turns a knob or clicks a page in a render. To check what a knob does to the sound, give its control two values
from the script in turn, compare, and take that out again. Ask the musician to try the knob, the page and the lights.

To check the types as an editor does, once the studio has been rendered or opened:

```bash
"$DANDRUM/web/studio-runtime/node_modules/.bin/tsc" -p .
```

While the studio is open, `log/` says what was applied, what was refused and why, and what the script prints with
`console.log`. After you save a file, read the end of the newest one there. A file with a mistake is not applied, and
what worked before plays on.

The musician opens the studio with `"$DANDRUM/demo" --built studio -- "$PWD"`. If that says the studio is not built, they
run `"$DANDRUM/demo" studio -- "$PWD"` once, which builds the host and opens it. Say what you checked and that you have
not heard it.

## Save, and go back

While the studio is open every change that is applied is recorded, and nothing recorded is lost. So try things: each
can be undone. When something works, or before a large change, make a version of it.

```bash
"$DANDRUM/demo" --built studio -- changes "$PWD"                          # what is new since the last version
"$DANDRUM/demo" --built studio -- save "$PWD" "Bass follows the new chords; hats swing harder"
"$DANDRUM/demo" --built studio -- versions "$PWD"
"$DANDRUM/demo" --built studio -- timeline "$PWD"                         # every recorded change, with its id
"$DANDRUM/demo" --built studio -- restore "$PWD" <version or id> patches/bass.yaml
```

- **Say what changed in the music**, and not which files. Read `changes` first, as the musician may have changed things
  as well. To say more about an earlier version, use `note "$PWD" <version> "text"`.
- `restore` with no path brings back everything, with `songs/verse` one song, and with `--instrument` all but the
  songs. It is heard at once if the studio is open, and can be undone with the snapshot before it.
- Versions are git tags, kept apart from the studio's branch. Do not rewrite or delete tags or `refs/studio`. Dandrum
  never pushes: if the musician wants a copy elsewhere, push the tag.
- A large file stays in the history for good. Keep recordings out with `.gitignore`. What must not be there, such as a
  sample that may not be shared, `forget "$PWD" <path> <path>` takes out of everything. Only on the musician's word.

If something does not start, `"$DANDRUM/demo" --built studio -- check "$PWD"` says what is missing on this computer and
what installs it. Ask the musician before you install anything.

## When Dandrum cannot do it

Do not change Dandrum. Tell the musician plainly what is missing, write it in `REQUESTS.md` here, and go on with what
can be built.
