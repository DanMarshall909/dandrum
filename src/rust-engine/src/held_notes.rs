//! The keys a monophonic instrument holds. The newest one sounds; when it is
//! released, the newest of the others takes over.

use crate::oscillator::OSCILLATOR_BASE_HZ;
use crate::script::ScriptEvent;

/// Every MIDI note, so that adding one can never overflow.
const CAPACITY: usize = 128;
const FULL_VELOCITY: f32 = 127.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Key {
    note: u8,
    velocity: u8,
}

/// What the instrument should play. It keeps the last note after its release.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sounding {
    pub frequency: f32,
    pub pitch_ratio: f32,
    pub velocity: f32,
    /// Whether the note followed another without a gap.
    pub slide: bool,
}

#[derive(Clone, Debug)]
pub struct HeldNotes {
    /// The first `count` are held, oldest first.
    keys: [Key; CAPACITY],
    count: usize,
    sounding: Sounding,
}

impl HeldNotes {
    pub fn new() -> Self {
        Self {
            keys: [Key::default(); CAPACITY],
            count: 0,
            sounding: Sounding::default(),
        }
    }

    pub fn sounding(&self) -> Sounding {
        self.sounding
    }

    /// Takes a key event and says whether it opens or closes the gate.
    pub fn apply(&mut self, event: &ScriptEvent) -> bool {
        let was_held = self.count > 0;
        match *event {
            ScriptEvent::NoteOn { note, velocity } => {
                self.remove(note);
                self.keys[self.count] = Key { note, velocity };
                self.count += 1;
                self.sound_newest(was_held);
                !was_held
            }
            ScriptEvent::NoteOff { note } => {
                let sounded = was_held && self.keys[self.count - 1].note == note;
                self.remove(note);
                if sounded && self.count > 0 {
                    self.sound_newest(true);
                }
                if self.count == 0 {
                    self.sounding.slide = false;
                }
                sounded && self.count == 0
            }
        }
    }

    fn remove(&mut self, note: u8) {
        let held = &self.keys[..self.count];
        if let Some(index) = held.iter().position(|key| key.note == note) {
            self.keys.copy_within(index + 1..self.count, index);
            self.count -= 1;
        }
    }

    fn sound_newest(&mut self, slide: bool) {
        let key = self.keys[self.count - 1];
        let frequency = midi_note_to_freq(key.note);
        self.sounding = Sounding {
            frequency,
            pitch_ratio: frequency / OSCILLATOR_BASE_HZ,
            velocity: f32::from(key.velocity) / FULL_VELOCITY,
            slide,
        };
    }
}

fn midi_note_to_freq(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: u8 = 69;
    const A5: u8 = 81;
    const A6: u8 = 93;

    fn on(note: u8, velocity: u8) -> ScriptEvent {
        ScriptEvent::NoteOn { note, velocity }
    }

    fn off(note: u8) -> ScriptEvent {
        ScriptEvent::NoteOff { note }
    }

    /// Whether the gate moved, the frequency, the velocity and the slide.
    fn play(notes: &mut HeldNotes, event: ScriptEvent) -> (bool, f32, f32, bool) {
        let gate = notes.apply(&event);
        let now = notes.sounding();
        (gate, now.frequency, now.velocity, now.slide)
    }

    #[test]
    fn releasing_the_newest_key_returns_to_the_newest_still_held() {
        let mut notes = HeldNotes::new();
        play(&mut notes, on(A4, 127));
        play(&mut notes, on(A5, 0));
        play(&mut notes, on(A6, 127));
        assert_eq!(
            play(&mut notes, off(A6)),
            (false, 880.0, 0.0, true),
            "the key before should sound at its own velocity, slid to, with the gate open"
        );
        assert_eq!(
            play(&mut notes, off(A5)),
            (false, 440.0, 1.0, true),
            "then the oldest"
        );
        assert_eq!(
            play(&mut notes, off(A4)),
            (true, 440.0, 1.0, false),
            "the last release should close the gate and keep the pitch"
        );
    }

    #[test]
    fn releasing_an_older_key_changes_nothing_and_it_does_not_return() {
        let mut notes = HeldNotes::new();
        play(&mut notes, on(A4, 127));
        play(&mut notes, on(A5, 127));
        assert_eq!(play(&mut notes, off(A4)), (false, 880.0, 1.0, true));
        assert_eq!(
            play(&mut notes, off(A5)),
            (true, 880.0, 1.0, false),
            "a released key should not sound again"
        );
    }

    #[test]
    fn a_key_struck_twice_is_held_once() {
        let mut notes = HeldNotes::new();
        play(&mut notes, on(A4, 127));
        play(&mut notes, on(A4, 127));
        assert!(
            notes.apply(&off(A4)),
            "one release should end it, or a missing note-off would hang"
        );
        assert!(!notes.apply(&off(A4)), "a second release should do nothing");
    }

    #[test]
    fn every_midi_note_can_be_held_at_once() {
        let mut notes = HeldNotes::new();
        for _ in 0..2 {
            for note in 0..CAPACITY as u8 {
                notes.apply(&on(note, 1));
            }
        }
        let closings = (0..CAPACITY as u8)
            .filter(|&note| notes.apply(&off(note)))
            .count();
        assert_eq!(closings, 1, "only the last release should close the gate");
    }
}
