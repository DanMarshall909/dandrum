//! A scheduler driven as a host would, for the tests.

use crate::*;

pub(crate) const RATE: f64 = 48_000.0;

pub(crate) struct Rig {
    pub control: Control,
    pub player: Player,
}

impl Rig {
    pub fn new(sample_rate: f64, tempo: f64) -> Self {
        let (mut control, player) = scheduler(sample_rate).expect("the sample rate is usable");
        assert!(control.set_tempo(tempo), "{tempo} is a tempo in range");
        Self { control, player }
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
            self.player.render(&mut levels[..size]);
            left -= size;
        }
    }

    pub fn position(&self) -> f64 {
        self.control.status().position
    }
}
