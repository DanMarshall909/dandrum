//! What logic outside the audio thread uses.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use rtrb::{Producer, RingBuffer};

use crate::{Event, MAXIMUM_TEMPO, MINIMUM_TEMPO, Player};

/// The most events that can wait or sound at once.
pub const CAPACITY: usize = 4096;
/// Room in the queue for Play, Stop, tempo changes and the like.
const COMMANDS: usize = 256;

pub(crate) enum Command {
    Play,
    Stop,
    Clear { track: u32, from: f64 },
    Tempo(f64),
    Ramps,
    Schedule(Event),
}

/// What the audio thread tells the other. Each value stands alone, so none needs
/// an order among the others.
#[derive(Default)]
pub(crate) struct Shared {
    position: AtomicU64, // the bits of an f64
    is_playing: AtomicBool,
    /// Events that were handed over and are not over yet.
    held: AtomicUsize,
    pub late_notes: AtomicU64,
    pub late_changes: AtomicU64,
    pub late_ramps: AtomicU64,
}

impl Shared {
    pub fn publish(&self, position: f64, is_playing: bool) {
        self.position.store(position.to_bits(), Relaxed);
        self.is_playing.store(is_playing, Relaxed);
    }

    /// Makes room for as many new events as are over.
    pub fn release(&self, events: usize) {
        self.held.fetch_sub(events, Relaxed);
    }
}

/// How playback stood after the last rendered block.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    /// In beats from Play.
    pub position: f64,
    pub is_playing: bool,
    /// Events that were handed over after their beat, since the start.
    pub late_notes: u64,
    pub late_changes: u64,
    pub late_ramps: u64,
    /// Events that `Control::schedule` did not take, since the start.
    pub refused: u64,
}

/// The half that hands work over. Nothing here waits for the audio thread, and
/// everything takes effect at the start of the next block, in the order it was
/// called. A call that answers `false` was refused and changes nothing.
pub struct Control {
    commands: Producer<Command>,
    shared: Arc<Shared>,
    refused: u64,
}

pub(crate) fn is_rate(sample_rate: f64) -> bool {
    sample_rate.is_finite() && sample_rate > 0.0
}

/// Both halves of a stopped scheduler, or nothing if the rate is not a positive
/// number of frames per second.
pub fn scheduler(sample_rate: f64) -> Option<(Control, Player)> {
    if !is_rate(sample_rate) {
        return None;
    }
    let (commands, arriving) = RingBuffer::new(CAPACITY + COMMANDS);
    let shared = Arc::new(Shared::default());
    let player = Player::new(sample_rate, arriving, shared.clone());
    let control = Control {
        commands,
        shared,
        refused: 0,
    };
    Some((control, player))
}

impl Control {
    /// Starts from beat 0, also while playing. Notes that sound are ended first.
    ///
    /// To start again with new events, call `stop`, `schedule` and then `play`. A block
    /// may be rendered between any two calls, and what is scheduled while the old run
    /// still plays belongs to it.
    pub fn play(&mut self) -> bool {
        self.send(Command::Play)
    }

    /// Refuses a tempo outside `MINIMUM_TEMPO` to `MAXIMUM_TEMPO`.
    pub fn set_tempo(&mut self, beats_per_minute: f64) -> bool {
        (MINIMUM_TEMPO..=MAXIMUM_TEMPO).contains(&beats_per_minute)
            && self.send(Command::Tempo(beats_per_minute))
    }

    /// Gives what is left of every ramp once more, for a track that has been made anew and has its
    /// controls where they were.
    pub fn give_ramps(&mut self) -> bool {
        self.send(Command::Ramps)
    }

    pub fn status(&self) -> Status {
        Status {
            position: f64::from_bits(self.shared.position.load(Relaxed)),
            is_playing: self.shared.is_playing.load(Relaxed),
            late_notes: self.shared.late_notes.load(Relaxed),
            late_changes: self.shared.late_changes.load(Relaxed),
            late_ramps: self.shared.late_ramps.load(Relaxed),
            refused: self.refused,
        }
    }

    /// Drops what waits and fades out what sounds. Notes are held until the fade is
    /// over.
    pub fn stop(&mut self) -> bool {
        self.send(Command::Stop)
    }

    /// Takes back what waits at or after a beat, on one track or on `ALL_TRACKS`. What
    /// has started goes on to its end.
    pub fn clear(&mut self, track: u32, from_beat: f64) -> bool {
        !from_beat.is_nan()
            && self.send(Command::Clear {
                track,
                from: from_beat,
            })
    }

    /// Hands events over in any order, and answers how many were taken, counted from
    /// the first. It stops at one that makes no sense or does not fit. An event takes
    /// room until it is over, so a note does while it sounds.
    pub fn schedule(&mut self, events: &[Event]) -> usize {
        self.schedule_all(events.iter().copied().map(Some))
    }

    /// As `schedule`, where nothing stands for an event that makes no sense.
    pub(crate) fn schedule_all(
        &mut self,
        mut events: impl ExactSizeIterator<Item = Option<Event>>,
    ) -> usize {
        let count = events.len();
        let taken = events
            .by_ref()
            .take_while(|event| event.is_some_and(|event| self.schedule_one(event)))
            .count();
        self.refused += (count - taken) as u64;
        taken
    }

    fn schedule_one(&mut self, event: Event) -> bool {
        // Only this half adds to the count, so the room found here cannot shrink. The
        // queue has room for every event besides its commands.
        let has_room = self.shared.held.load(Relaxed) < CAPACITY;
        if !(event.is_valid() && has_room) {
            return false;
        }
        self.shared.held.fetch_add(1, Relaxed);
        let is_sent = self.send(Command::Schedule(event));
        if !is_sent {
            self.shared.release(1);
        }
        is_sent
    }

    fn send(&mut self, command: Command) -> bool {
        self.commands.push(command).is_ok()
    }
}
