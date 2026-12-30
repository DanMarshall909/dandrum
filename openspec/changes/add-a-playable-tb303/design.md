## Decisions

- **Overlapping notes slide.** A TB-303 sets slides per step in its sequencer. A MIDI note has no such flag, and overlap is
  the convention of 303-style plugins. A slide does not restart the envelopes.
- **Velocity 100 switches the accent.** The hardware's accent is on or off, so velocity below 100 does nothing. This
  departs from the usual synth, where velocity is continuous. The `accent` knob sets how strong an accent is.
- **Knobs are fitted to 400 recorded notes.** One value was fitted for each of the five knob positions, then replaced by
  the simplest law through them. Cutoff and resonance are linear, envelope modulation and accent follow the square of
  the knob. `cutoff` spans what the hardware's knob does, 170 Hz to 1.55 kHz.
- **The default `level` cannot clip.** The top of the knob is about 4 dB of extra gain.
- **YAML only.** Everything is composed from existing modules, so no primitive was added.
- **Notes come from `midi_input`.** An `event` port reaches only a `poly`; wired to another module it stays silent.

- **A slid accent carries on.** The hardware's envelope is a discharging capacitor, and an accent only discharges it faster.
- **Releasing the newest key ends the sound**, even with an older key held. `note_to_control` works this way. Most mono
  synths return to the older note, so this departs from the convention. It is raised with the owner, not decided here.

## Not modelled

Accents that build up over successive accented notes: the recordings are three seconds apart and cannot show it.
