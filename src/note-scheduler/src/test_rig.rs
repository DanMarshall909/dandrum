//! A scheduler driven as a host would, for the tests.

use crate::*;

pub(crate) const RATE: f64 = 48_000.0;
/// At 48 kHz and 120 beats per minute, as `Rig::playing` plays.
pub(crate) const BEAT: u64 = 24_000;
pub(crate) const BLOCK_SIZES: [usize; 4] = [1, 64, 511, 4096];

pub(crate) struct Rig {
    pub control: Control,
    pub player: Player,
    /// Everything that happened, with its frame counted from the first block.
    pub heard: Vec<(u64, Output)>,
    /// The level of every frame.
    pub levels: Vec<f32>,
    frames: u64,
}

impl Rig {
    pub fn new(sample_rate: f64, tempo: f64) -> Self {
        let (mut control, player) = scheduler(sample_rate).expect("the sample rate is usable");
        assert!(control.set_tempo(tempo), "{tempo} is a tempo in range");
        Self {
            control,
            player,
            heard: Vec::new(),
            levels: Vec::new(),
            frames: 0,
        }
    }

    /// At 48 kHz and 120 beats per minute, where a beat is 24,000 frames.
    pub fn playing() -> Self {
        let mut rig = Self::new(RATE, 120.0);
        assert!(rig.control.play());
        rig
    }

    /// Renders `frames` in blocks of `block`, the last one shorter if need be.
    pub fn run(&mut self, frames: usize, block: usize) {
        let mut levels = vec![0.0; block];
        let mut left = frames;
        while left > 0 {
            let size = left.min(block);
            for output in self.player.render(&mut levels[..size]) {
                assert!((output.frame as usize) < size, "inside its block");
                self.heard
                    .push((self.frames + u64::from(output.frame), *output));
            }
            self.levels.extend(&levels[..size]);
            self.frames += size as u64;
            left -= size;
        }
    }

    pub fn schedule(&mut self, events: &[Event]) {
        assert_eq!(self.control.schedule(events), events.len());
    }

    /// The note starts and ends so far: frame, track, note number.
    pub fn notes(&self, kind: OutputKind) -> Vec<(u64, u32, u32)> {
        self.heard
            .iter()
            .filter(|(_, output)| output.kind == kind)
            .map(|(frame, output)| (*frame, output.track, output.number))
            .collect()
    }

    pub fn starts(&self) -> Vec<(u64, u32, u32)> {
        self.notes(OutputKind::NoteStart)
    }

    pub fn ends(&self) -> Vec<(u64, u32, u32)> {
        self.notes(OutputKind::NoteEnd)
    }

    pub fn position(&self) -> f64 {
        self.control.status().position
    }
}

pub(crate) fn note(track: u32, beat: f64, note: u8, length: f64) -> Event {
    Event {
        track,
        beat,
        action: Action::Note {
            note,
            velocity: 0.5,
            length,
        },
    }
}

pub(crate) fn change(track: u32, beat: f64, control: u32, value: f32, length: f64) -> Event {
    Event {
        track,
        beat,
        action: Action::Change {
            control,
            value,
            length,
        },
    }
}
