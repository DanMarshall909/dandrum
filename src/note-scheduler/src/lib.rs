//! Makes notes and control changes happen on their exact frame.
//!
//! Logic outside the audio thread hands events over through a [`Control`], ahead of
//! the playhead. The audio thread renders a [`Player`] block by block and is told
//! what happens on which frame. Times are in beats from Play.

mod control;
mod event;
pub mod ffi;
mod level;
mod player;
mod transport;
mod waiting;

#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod clear_tests;
#[cfg(test)]
mod ffi_tests;
#[cfg(test)]
mod note_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod stop_tests;
#[cfg(test)]
mod test_rig;
#[cfg(test)]
mod transport_tests;

pub use control::{CAPACITY, Control, Status, scheduler};
pub use event::{ALL_TRACKS, Action, Event, Output, OutputKind};
pub use player::{Clock, Player};
pub use transport::{MAXIMUM_TEMPO, MINIMUM_TEMPO, START_TEMPO};
