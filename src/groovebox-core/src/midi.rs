//! What the sequencer and the CLAP host both need to know about MIDI.

pub(crate) const NOTE_OFF: u8 = 0x80;
pub(crate) const NOTE_ON: u8 = 0x90;
pub(crate) const CONTROL_CHANGE: u8 = 0xB0;
pub(crate) const PITCH_BEND: u8 = 0xE0;
pub(crate) const STATUS_MASK: u8 = 0xF0;
pub(crate) const CHANNEL_MASK: u8 = 0x0F;
/// The controller of the pedal that lets notes go on after their keys.
pub(crate) const SUSTAIN: u8 = 64;
/// The most events in one block. The app has the same limit.
pub(crate) const MAX_EVENTS: usize = 4096;
/// Room kept so that a note end is never the event that does not fit.
pub(crate) const EVENTS_KEPT_FOR_ENDS: usize = 1024;
