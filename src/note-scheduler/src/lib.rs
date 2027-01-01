//! Makes notes and control changes happen on their exact frame.
//!
//! Logic outside the audio thread hands events over through a [`Control`], ahead of
//! the playhead. The audio thread renders a [`Player`] block by block and is told
//! what happens on which frame. Times are in beats from Play.

mod control;
mod player;
mod transport;

#[cfg(test)]
mod test_rig;
#[cfg(test)]
mod transport_tests;

pub use control::{Control, Status, scheduler};
pub use player::Player;
pub use transport::{MAXIMUM_TEMPO, MINIMUM_TEMPO, START_TEMPO};
