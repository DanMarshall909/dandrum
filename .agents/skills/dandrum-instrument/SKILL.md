---
name: dandrum-instrument
description: Start here when a musician asks you to build them an instrument, a sequencer, a sound or a track with Dandrum, as opposed to changing Dandrum itself. Says what you may touch, which skill to use for each step, and what to do when Dandrum cannot do something yet.
---

# Build an instrument with Dandrum

Three parties are involved. The musician says how they want to make music and plays the result. You build their
instrument. Dandrum supplies the building blocks: sound, sequencing, plugin hosting and files.

The question to ask of every choice is the musician's: "How does this empower the musician to create what they're
after, NOT how do I make this like everything else." Read `docs/vision.md` once.

## What you may touch

- Work in the musician's own folder, outside this repository. Ask where, or use `~/Music/Dandrum/<name>/`.
- Do not change anything inside the Dandrum repository. Its `AGENTS.md` from "Project Shape" onwards is for people
  maintaining Dandrum and does not apply to you.
- Never overwrite a file of the musician's without looking at it and asking first.
- A plugin or an app of the musician's own, with its own title and page, is a product: a folder under `products/`
  inside the repository. Adding one is a change to Dandrum, made by someone maintaining it with the skill
  `dandrum-new-product`. Say so, and ask before leaving the musician's folder to do it.

## A studio, or a groovebox project

- **A studio** is the musician's own instrument: a folder with sounds, a script that decides what plays, pages and
  bindings for knobs, pads and keys, all changed while it plays. Make one with `./scaffold new studio <path>` and then
  follow the `AGENTS.md` inside it. Choose it for a sequencer, a screen or a way of playing of their own.
- **A groovebox project** is a file of patterns for the groovebox app as it is. The steps below are for it.

## The steps and their skills

1. `dandrum-set-up`: get from a clone to a first sound.
2. One style skill, if the musician names a style: `dandrum-style-deep-house`, `dandrum-style-glitch-hop`,
   `dandrum-style-jazz`. A style skill is a starting point. What the musician asks for wins over it.
3. `dandrum-make-a-sound`: each sound is a patch, a YAML file.
4. `dandrum-make-a-groove`: tracks, patterns and steps are a groovebox project, also a YAML file.

## Names

Use the domain term for anything stored in a file: `gain`, `cutoff`, `decay_ms`. If the musician wants to call the
gain "awesomeness", say that the file will say `gain` and offer the fun word as a label on screen. Follow
`docs/nomenclature.md`.

Push back to a degree. Where a request departs from convention and convention would cost the musician nothing,
offer the conventional form. Where the departure is how they want to play, build it.

## When Dandrum cannot do it

Use wiring first (a patch or a project file), a building block second, a script last. A script module handles events
and controls only, and a script is a sign that a block may be missing.

If the instrument needs something Dandrum does not offer, do not work around it by editing Dandrum. Stop, tell the
musician plainly what is missing, and write it down in `REQUESTS.md` in their folder: what they wanted to do, what
you tried, and the tool or block that would have made it possible. Then carry on with what can be built. Offer to
open an issue on the Dandrum repository with those requests, and do it only if the musician agrees.

## What is not possible yet

Know these before you promise anything:

- How the groovebox app is played (which pad or knob does what, modes, lights) is fixed inside it. In a studio you
  decide all of that in files.
- The groovebox's screen can only start and end notes on the selected track and read which track is selected and whether the
  groovebox plays or records (`web/groovebox/README.md`). The drum pad screen is built this way. A screen cannot
  be added to it without changing Dandrum, and cannot turn knobs, choose patterns or edit steps. A product's own screen
  (`dandrum-new-product`) can play notes and move its patch's controls, and is a change to Dandrum.
- `dandrum-cli validate` is not implemented. Rendering is the check.
- A groovebox project cannot name a patch file. See `dandrum-make-a-groove` for the manual step.
- No tool renders a whole groovebox project to a sound file. A studio can be rendered whole.
- Time signatures other than 4/4.

## Finish

Tell the musician where the files are, the one command that opens them, what you could not build, and what is in
`REQUESTS.md`.
