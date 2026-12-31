use crate::bindings::CallsSoFarReply;
use std::sync::atomic::Ordering;

/// The number of calls that reached an implementation before this one.
pub fn calls_so_far() -> CallsSoFarReply {
    CallsSoFarReply { count: crate::CALLS.load(Ordering::SeqCst) }
}
