//! What the host multiplies its output by, frame by frame.

/// A level that moves evenly to where it is going and stays there.
pub(crate) struct Level {
    from: f32,
    to: f32,
    frames: u64,
    done: u64,
}

impl Level {
    pub const FULL: Self = Self {
        from: 1.0,
        to: 1.0,
        frames: 0,
        done: 0,
    };

    /// The next frame has the level of now, and the one `frames` later has `to`.
    pub fn move_to(&mut self, to: f32, frames: u64) {
        *self = Self {
            from: self.now(),
            to,
            frames,
            done: 0,
        };
    }

    pub fn frames_left(&self) -> u64 {
        self.frames - self.done
    }

    pub fn fill(&mut self, levels: &mut [f32]) {
        for level in levels {
            *level = self.now();
            self.done = (self.done + 1).min(self.frames);
        }
    }

    fn now(&self) -> f32 {
        if self.done == self.frames {
            return self.to;
        }
        let part = self.done as f64 / self.frames as f64;
        (f64::from(self.from) + f64::from(self.to - self.from) * part) as f32
    }
}
