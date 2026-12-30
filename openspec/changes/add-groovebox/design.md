## Context

JUCE owns audio and MIDI devices and Rust owns event state (AGENTS.md). JUCE 8.0.6 hosts VST3 but not CLAP. Dandrum's own
plugins exist in both formats.

## Decisions

- **A separate Rust crate.** The sequencer needs nothing from the engine, and an app that hosts Dandrum's plugins must
  not also link the engine. The sequencer never sees a device or a plugin: it takes MIDI and returns events per track.
- **The conventions of current grooveboxes.** Sixteen step buttons with pages, a REC button that records live while the
  loop plays and step by step while it is stopped, parameter locks, per-track length, pattern changes that wait for the
  end of the loop, swing, mutes, and undo.
- **Integer ticks, 96 per step.** Every tick is handled in order, so a note end always precedes the note that repeats it.
- **Knobs send MIDI CC, or set a plugin parameter.** A plugin parameter changes at the start of the audio block that holds
  the step, so it can be early by up to one block. Notes and CC are exact to the sample.
- **CLAP hosting in Rust over `clap-sys`, shown to JUCE as an `AudioPluginFormat`.** Scanning, chains, state and editors
  then work the same for both formats. A loaded CLAP library stays loaded until the app quits, because toolkits such as
  GTK cannot be unloaded safely.
- **"VSTi" means VST3.** The VST2 SDK can no longer be licensed.
- **YAML plus a folder for plugin state.** Plugin state is binary, often hundreds of kilobytes. It goes in
  `<project>.plugins/` beside the YAML, which names each file. The YAML alone still opens, with plugins at their defaults.
- **A lock shared by the panel and the audio callback**, held for the length of one command. It is the debt AGENTS.md
  already accepts for the demo app. Loading, saving and creating plugins happen outside it.

## Not included

Audio tracks and recording of audio, a song mode, MIDI clock, latency compensation between tracks, plugin sandboxing and
sample-accurate plugin parameters.

## Risks

- A plugin that crashes takes the app with it. A scan remembers the file it was reading and skips it the next time.
