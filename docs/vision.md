# What Dandrum is for

This page states the goal of Dandrum in the owner's words. Plans are checked against it. It says what Dandrum is for, not
how it is built.

## The theme

> "The overarching theme should always be: how does this empower the musician to create what they're after, NOT how do I
> make this like everything else."

Every choice below is judged by this first.

Convention still has a place: "we want pushback to a degree so that convention is followed where it makes little
difference." A name such as "awesomeness" for gain is pushed back on, because it is not a domain term. It "may be a fun
label in the UI, but that can be translated at that point."

## The goal

> "I want to provide the tools for an LLM to create tools for a musician to make music the way THEY want to do it."

> "The point of this exercise is not to emulate a 303 or 909. It's to create a platform that makes building your own
> musical platform possible. The DSP is done for you in Rust. You talk to your AI agent and it builds out an instrument
> for your performance."

Three take part:

| Who | Does what |
|---|---|
| The musician | says how they want to make music, and plays |
| Their AI agent | builds the instrument from that conversation, and changes it as they play |
| Dandrum | gives the agent the building blocks |

## A workshop, not a shelf of instruments

Added on 2027-01-01.

> "It should be a workshop that can be hardened into a more serious product. It's for me at first, but I think this
> could become something serious musicians who want ultimate freedom in their software would put the effort into
> doing."

> "Max MSP or React are very technical, but they also are hard to use. This is just technical."

> "Dandrum should stay the host and API, but really the selling point is not canned instruments. It's the ability to
> make anything you can dream of rather than have something capable of doing it with hundreds of hours of work."

- **Dandrum is a host and an API.** Examples exist to teach an agent, not to be the product.
- **The musician's work is a studio**: a folder of sounds, logic and screens in their own git repository. "Agent
  knowledge can live in people's own repos, which is where their studios should live."
- **Nothing in a studio is compiled.** "C++/Rust is hard to iterate fast with. TypeScript/React is simple." Sound and
  timing stay in Rust; what to play and how it looks are TypeScript that takes effect when the file is saved.
- **Git is the undo.** "Keep the commit history. It's the ultimate undo and allows people to go back in time."
- **Set-up is a conversation.** "Most people use AI now. A setup skill could install the right components rather
  than a full-on installer."
- **The groovebox is a demo.** "The groovebox is not an end in its own right - it's a nice demo of what you can
  build." It is frozen, and is to be rebuilt as a studio.

### Where it could go

These follow from the above. They are not the owner's words, and the order is a suggestion.

1. A studio you play: one musician and one agent make a sequencer.
2. A studio that checks itself: the host renders it to numbers and keeps a log, so the agent stops guessing.
3. A studio that replaces the groovebox: the proof that the API is enough.
4. Tracks that know about each other, and third-party plugins through one adapter.
5. Studios made of parts that one studio borrows from another.
6. Studios that travel: sharing is cloning, and a studio can be built as a plugin for a DAW.
7. The instrument changes while it is played, on the next bar, with the step before it kept.

On the history of a studio, the owner: "you could literally branch off a part that you're experimenting with and
build from there. Go back if you don't like it... maybe get AI to merge in a nice patch or change elsewhere." So
a studio's history is a tree of experiments, and an agent can carry a good idea from one line, or from someone
else's studio, into another.

A hardened studio, when that is built, is one that is locked against change, passes its own tests, names the host
version it needs, and renders the same as a recording of itself.

## Two layers

| Layer | Made by | Holds |
|---|---|---|
| Building blocks | Dandrum, in Rust | sound, exact timing, input from controllers and their lights, hosting plugins, files |
| An instrument | a musician and their agent | which control does what, the modes, the colours, the sounds, how parts are built, and how it sequences |

Hardware such as the TB-303, the TR-909 and the MPC is a source of ideas. No instrument has to work like them.

## Two edges

> "Building a GUI and wiring up some YAML based on provided agentic skills is all I'd really want an agent to have to do."

> "I don't really want to tie it to React. But I do want to isolate it from the nastiness of VST/CLAP etc."

- **Towards the screen, Dandrum is open.** An instrument's screen can be made with any technology, or left out. Dandrum gives
  it one way to see what the instrument is doing and to tell it what to do. React is what a new studio starts with,
  because it is quick to change; the contract does not depend on it.
- **Towards the host, Dandrum is closed.** Plugin formats, windows inside a DAW, saving with a project and audio devices are
  Dandrum's work. An agent never meets them.
- **Skills come with it.** They tell an agent how to do each job and how to check it.

## Scripts

Small scripts that shape notes are "desirable as an advanced feature. What I don't want is for it to be a shortcut to wider
antipatterns."

Wiring comes first, a building block second and a script last. A script is a sign that a block may be missing.

This was said of scripts inside a sound. Since 2027-01-01 the logic of an instrument (its sequencer, its modes, its
screens) is meant to be the musician's own TypeScript in their studio, so that changing it never means changing
Dandrum. The warning still holds there: when many studios write the same thing, it is a missing block.

## Two tests

1. **For an instrument:** can the musician do it in the middle of a phrase, without stopping the music or reading a screen?
2. **For the platform:** could an agent have built it from the conversation, without changing Dandrum itself?

## What the building blocks must be

These follow from the goal. They are not the owner's words.

- **Written as files an agent can read and write**, such as YAML and small scripts, with documentation that an agent can find.
- **Changed while the music plays.** A new idea is heard in seconds, not after a build.
- **Clear when wrong.** A mistake is refused with a message that says what to fix, so the agent can fix it.
- **Safe.** Nothing an agent writes can stop the sound or crash the instrument. The blocks keep the timing.
- **Checked without the musician.** The agent can render sound and replay recorded controller input to test its work.

## Where this stands

- **Sound is there.** A patch is a YAML file that wires Rust modules together, small scripts can reshape its notes, and the
  Patch Player reloads a patch while it plays. An agent made an acid synth, a delay and a reverb this way in minutes.
- **Playing is not.** Which pad does what, modes, lights, loops and how parts are built are written into the app. Each idea
  about them needs a change to Dandrum itself. Closing this gap is the main work, and
  `openspec/changes/add-note-scheduler` is its first slice: a host that opens a studio folder.

## The first instrument

The owner's own instrument is the first one built on the platform. It shows whether the platform works. What follows is
about that instrument only; another musician's would differ in every line.

### What it should feel like

> "A platform that I can create new music on the fly with, sort of like playing a guitar. Electronic music is usually not
> like that, especially through a DAW."

- "Easy experimentation, with power if you need it."
- "Take what is amazing about the MPC and remove the annoying parts."
- "The musician can work off muscle memory."

> "Building up a track. Some parts longer than others. Drum parts may repeat every 32 beats, but the bassline, stabs and
> chords may vary."

> "Zoom into a part of a loop and refine it, maybe the timing on a ghost snare, but then have that sub-loop replicate
> throughout the rest of the loop."

### The music

| Style | What it needs most |
|---|---|
| Deep house | chords over a steady groove; it combines drum programming and synths |
| Deep hip-hop | feel: loose timing, how hard each hit lands, chopped samples |
| Groovy tribal techno | layered percussion of different lengths that changes slowly |
| Hypnotic techno, such as Der Dritte Raum's "Hale Bopp" | one simple line, played with the knobs for minutes |

### The sound

What the owner loves in "Hale Bopp":

- "The analogue sounding synths."
- "The stereo separation as part of the tune."
- "The simple melodies with more complex layers on top in the correct key."
- "Gorgeous interplay between the bass, filter sweeps and the right amount of space between the beats (it's not muddy)."

### The controller

A Pioneer DDJ-SX2 and a MIDI keyboard. The DDJ-SX2 is used as a MIDI controller with pads, knobs, faders and wheels: "let's
not overplay the DJ thing."

## The plans

Two plans were written before the goal above was stated. They describe the first instrument as changes to the app:

- `openspec/changes/add-groovebox-pads`: pads, modes, note colours, volumes and loading instruments by hand.
- `openspec/changes/add-groovebox-subloops`: parts made of subloops, and a focus for refining a passage.

Both are changes to the groovebox app, which is now frozen, so neither will be built as written. Each mixes the two layers. Pads that report how hard they are hit, lights, subloops and the focus are building blocks. "The
left wheel sets the start" and "C is red" belong to the owner's instrument. The building blocks belong in the studio host, and the rest in the owner's own studio.

Found for the first instrument and not planned: a place from left to right for each track, tone controls, smooth knobs,
bass that gives way to the kick, analogue patches for these styles, bringing parts in and out by hand, knob moves that last
for minutes, swing for each part, steps for a melody, chords from one pad, chopping samples, opening ready to play, and
time signatures other than 4/4.
