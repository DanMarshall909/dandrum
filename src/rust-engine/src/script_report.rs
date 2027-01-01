//! What went wrong in a script on the audio thread, for another thread to read.

use std::cell::UnsafeCell;
use std::fmt::{self, Display, Write};
use std::str;
use std::sync::atomic::{AtomicBool, Ordering};

const MOST_BYTES: usize = 400;

/// Text of a fixed room. What does not fit is cut off.
struct Text {
    bytes: [u8; MOST_BYTES],
    length: usize,
}

impl Write for Text {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let room = MOST_BYTES - self.length;
        let taken = text.floor_char_boundary(room);
        self.bytes[self.length..][..taken].copy_from_slice(&text.as_bytes()[..taken]);
        self.length += taken;
        // An error ends the writing, so that nothing follows a cut.
        if taken == text.len() {
            Ok(())
        } else {
            Err(fmt::Error)
        }
    }
}

/// Holds one thing that went wrong until it is taken. What goes wrong meanwhile is
/// dropped: a script that fails does so in every block.
pub(crate) struct ScriptReport {
    /// What the script is called where it is used.
    name: String,
    is_full: AtomicBool,
    text: UnsafeCell<Text>,
}

// SAFETY: one thread writes the text, only while it is not full, and another reads it,
// only while it is.
unsafe impl Sync for ScriptReport {}

impl ScriptReport {
    pub fn new(name: String) -> Self {
        let text = Text {
            bytes: [0; MOST_BYTES],
            length: 0,
        };
        Self {
            name,
            is_full: AtomicBool::new(false),
            text: UnsafeCell::new(text),
        }
    }

    /// For the one thread that runs the script.
    pub fn put(&self, problem: &impl Display) {
        if self.is_full.load(Ordering::Acquire) {
            return;
        }
        let text = unsafe { &mut *self.text.get() };
        text.length = 0;
        // That it was cut is no matter here.
        let _ = write!(text, "{problem}");
        self.is_full.store(true, Ordering::Release);
    }

    /// For one other thread.
    pub fn take(&self) -> Option<String> {
        if !self.is_full.load(Ordering::Acquire) {
            return None;
        }
        let text = unsafe { &*self.text.get() };
        let problem = str::from_utf8(&text.bytes[..text.length]).unwrap_or_default();
        let told = format!("The script '{}' failed: {problem}.", self.name);
        self.is_full.store(false, Ordering::Release);
        Some(told)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_is_held_until_it_is_taken() {
        let report = ScriptReport::new("chord".into());
        assert_eq!(report.take(), None);
        report.put(&"first");
        report.put(&"second");
        assert_eq!(report.take().unwrap(), "The script 'chord' failed: first.");
        assert_eq!(report.take(), None);
    }

    #[test]
    fn a_long_problem_is_cut_between_characters() {
        let report = ScriptReport::new(String::new());
        report.put(&format_args!("a{}{}", "é".repeat(MOST_BYTES), "more"));
        let told = report.take().unwrap();
        assert!(told.ends_with("éé."), "{told}");
        assert_eq!(told.matches('é').count(), (MOST_BYTES - 1) / 2);
    }
}
