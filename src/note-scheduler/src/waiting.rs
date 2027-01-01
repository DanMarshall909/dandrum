//! Events that wait for their beat, earliest first.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub(crate) struct Waiting<T> {
    pub track: u32,
    pub beat: f64,
    /// Counts arrivals, so that events of one beat happen in the order they came.
    arrival: u64,
    pub what: T,
}

/// A binary heap holds its greatest element on top: here the earliest event.
impl<T> Ord for Waiting<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .beat
            .total_cmp(&self.beat)
            .then(other.arrival.cmp(&self.arrival))
    }
}

impl<T> PartialOrd for Waiting<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> PartialEq for Waiting<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T> Eq for Waiting<T> {}

/// Its room is taken once, and the caller never puts in more.
pub(crate) struct WaitingList<T> {
    events: BinaryHeap<Waiting<T>>,
    arrivals: u64,
}

impl<T> WaitingList<T> {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            events: BinaryHeap::with_capacity(capacity),
            arrivals: 0,
        }
    }

    pub fn add(&mut self, track: u32, beat: f64, what: T) {
        self.arrivals += 1;
        self.events.push(Waiting {
            track,
            beat,
            arrival: self.arrivals,
            what,
        });
    }

    /// The beat of the earliest event.
    pub fn next_beat(&self) -> Option<f64> {
        self.events.peek().map(|event| event.beat)
    }

    /// Takes the earliest event if `is_due` says so of its beat.
    pub fn take_if(&mut self, is_due: impl FnOnce(f64) -> bool) -> Option<Waiting<T>> {
        self.next_beat()
            .is_some_and(is_due)
            .then(|| self.events.pop())
            .flatten()
    }
}
