//! Built-in DSP primitives, one file each, registered in `module_runtime`.

pub(super) mod adsr;
pub(super) mod audio_mixer;
pub(super) mod compensation_delay;
pub(super) mod control_mixer;
pub(super) mod convolution;
pub(super) mod curve_mapper;
pub(super) mod decay;
pub(super) mod dynamics_processor;
pub(super) mod echo;
pub(super) mod envelope_follower;
pub(super) mod event_filter;
pub(super) mod filter;
pub(super) mod frequency_splitter;
pub(super) mod gain;
pub(super) mod impulse;
pub(super) mod lfo;
pub(super) mod midi_input;
pub(super) mod multiply;
pub(super) mod noise;
pub(super) mod note_to_control;
pub(super) mod note_to_rate;
pub(super) mod oscillator;
pub(super) mod reverb;
pub(super) mod sampler;
pub(super) mod saturator;
pub(super) mod slew;
