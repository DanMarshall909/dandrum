//! The Rust side of the screen-bindings round-trip test: one hand-written function for each call of
//! `../bindings.json`, reached through the generated `bindings.rs`.
use std::sync::atomic::{AtomicI32, Ordering};

#[path = "../../generated/bindings.rs"]
pub mod bindings;

/// How many calls have reached an implementation, to show that a refused call reaches none.
pub static CALLS: AtomicI32 = AtomicI32::new(0);

pub fn count_call() {
    CALLS.fetch_add(1, Ordering::SeqCst);
}
