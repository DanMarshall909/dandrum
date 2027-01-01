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

    /// Drops the events for which `is_dropped` holds, and answers how many.
    pub fn drop_where(&mut self, is_dropped: impl Fn(&Waiting<T>) -> bool) -> usize {
        let before = self.events.len();
        self.events.retain(|event| !is_dropped(event));
        before - self.events.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_told_apart_by_beat_and_then_by_arrival() {
        let event = |beat, arrival| Waiting {
            track: 0,
            beat,
            arrival,
            what: (),
        };
        assert!(event(1.0, 1) == event(1.0, 1));
        assert!(event(1.0, 1) != event(1.0, 2));
        assert!(event(1.0, 1) != event(2.0, 1));
        assert!(event(1.0, 2) > event(2.0, 1), "the earlier beat is on top");
        assert!(event(1.0, 1) > event(1.0, 2), "then the earlier arrival");
    }
}
