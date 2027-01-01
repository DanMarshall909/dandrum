//! Where playback is, and on which frame a beat falls.

pub const MINIMUM_TEMPO: f64 = 20.0;
pub const MAXIMUM_TEMPO: f64 = 300.0;
/// Until one is set, as hosts commonly start.
pub const START_TEMPO: f64 = 120.0;

/// How far before its beat an event may happen, in beats: less than a thousandth of a
/// frame. Without it, a beat that a script added up, such as 0.1 + 0.2, could fall a
/// frame late.
const BEAT_ROUNDING: f64 = 1.0e-9;

const SECONDS_PER_MINUTE: f64 = 60.0;

/// Whether `beat` is at or past `other`, give or take the rounding.
pub(crate) fn is_at_or_past(beat: f64, other: f64) -> bool {
    beat >= other - BEAT_ROUNDING
}

pub(crate) struct Transport {
    sample_rate: f64,
    tempo: f64,
    /// The position at the last tempo change, and the frames rendered since. The
    /// position is worked out from both and never added up block by block, so the
    /// block size cannot move it.
    base: f64,
    frames: u64,
    /// The beat of the last frame rendered since Play, if there is one.
    last: Option<f64>,
}

impl Transport {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            tempo: START_TEMPO,
            base: 0.0,
            frames: 0,
            last: None,
        }
    }

    /// The beat of the next frame to render.
    pub fn position(&self) -> f64 {
        self.position_at(self.frames)
    }

    fn position_at(&self, frames: u64) -> f64 {
        self.base + frames as f64 * self.tempo / (SECONDS_PER_MINUTE * self.sample_rate)
    }

    pub fn beats_per_frame(&self) -> f64 {
        self.tempo / (SECONDS_PER_MINUTE * self.sample_rate)
    }

    /// Whether the frame of `beat` has been rendered.
    pub fn has_passed(&self, beat: f64) -> bool {
        self.last.is_some_and(|last| is_at_or_past(last, beat))
    }

    /// How many frames from the next one to the first at or past `beat`. A beat that
    /// has passed is 0 frames away.
    pub fn frames_until(&self, beat: f64) -> u64 {
        let beats = beat - BEAT_ROUNDING - self.base;
        let frame = (beats * SECONDS_PER_MINUTE * self.sample_rate / self.tempo).ceil();
        // A conversion from a float stops at the ends of the integer's range.
        (frame as u64).saturating_sub(self.frames)
    }

    pub fn rewind(&mut self) {
        self.base = 0.0;
        self.frames = 0;
        self.last = None;
    }

    pub fn set_tempo(&mut self, tempo: f64) {
        self.base = self.position();
        self.frames = 0;
        self.tempo = tempo;
    }

    /// The position stays as it is.
    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.base = self.position();
        self.frames = 0;
        self.sample_rate = sample_rate;
    }

    pub fn advance(&mut self, frames: usize) {
        if frames > 0 {
            self.frames += frames as u64;
            self.last = Some(self.position_at(self.frames - 1));
        }
    }
}
