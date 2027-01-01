//! What logic outside the audio thread uses.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use rtrb::{Producer, RingBuffer};

use crate::{Event, MAXIMUM_TEMPO, MINIMUM_TEMPO, Player};

/// The most events that can wait or sound at once.
pub const CAPACITY: usize = 4096;
/// Room in the queue for Play, Stop, tempo changes and the like.
const COMMANDS: usize = 256;

pub(crate) enum Command {
    Play,
    Tempo(f64),
    Schedule(Event),
}

/// What the audio thread tells the other. Each value stands alone, so none needs
/// an order among the others.
#[derive(Default)]
pub(crate) struct Shared {
    position: AtomicU64, // the bits of an f64
    is_playing: AtomicBool,
}

impl Shared {
    pub fn publish(&self, position: f64, is_playing: bool) {
        self.position.store(position.to_bits(), Relaxed);
        self.is_playing.store(is_playing, Relaxed);
    }
}

/// How playback stood after the last rendered block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    /// In beats from Play.
    pub position: f64,
    pub is_playing: bool,
}

/// The half that hands work over. Nothing here waits for the audio thread, and
/// everything takes effect at the start of the next block, in the order it was
/// called. A call that answers `false` was refused and changes nothing.
pub struct Control {
    commands: Producer<Command>,
    shared: Arc<Shared>,
}

/// Both halves of a stopped scheduler, or nothing if the rate is not a positive
/// number of frames per second.
pub fn scheduler(sample_rate: f64) -> Option<(Control, Player)> {
    if !(sample_rate.is_finite() && sample_rate > 0.0) {
        return None;
    }
    let (commands, arriving) = RingBuffer::new(CAPACITY + COMMANDS);
    let shared = Arc::new(Shared::default());
    let player = Player::new(sample_rate, arriving, shared.clone());
    Some((Control { commands, shared }, player))
}

impl Control {
    /// Starts from beat 0, also while playing. Notes that sound are ended first.
    pub fn play(&mut self) -> bool {
        self.send(Command::Play)
    }

    /// Refuses a tempo outside `MINIMUM_TEMPO` to `MAXIMUM_TEMPO`.
    pub fn set_tempo(&mut self, beats_per_minute: f64) -> bool {
        (MINIMUM_TEMPO..=MAXIMUM_TEMPO).contains(&beats_per_minute)
            && self.send(Command::Tempo(beats_per_minute))
    }

    pub fn status(&self) -> Status {
        Status {
            position: f64::from_bits(self.shared.position.load(Relaxed)),
            is_playing: self.shared.is_playing.load(Relaxed),
        }
    }

    /// Hands events over in any order, and answers how many were taken, counted from
    /// the first. It stops at one that makes no sense or does not fit.
    pub fn schedule(&mut self, events: &[Event]) -> usize {
        events
            .iter()
            .take_while(|event| event.is_valid() && self.send(Command::Schedule(**event)))
            .count()
    }

    fn send(&mut self, command: Command) -> bool {
        self.commands.push(command).is_ok()
    }
}
