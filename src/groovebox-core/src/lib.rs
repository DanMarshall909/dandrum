//! The parts of Dandrum Groovebox that need no audio device or window: patterns,
//! the sequencer, YAML projects and the CLAP host. The app calls them through `ffi`.
#![deny(dead_code)]

pub mod clap_host;
pub mod ffi;
mod midi;
pub mod pattern;
pub mod project;
pub mod sequencer;
