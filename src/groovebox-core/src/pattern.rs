//! What a project holds in memory. Every size is fixed, so that recording on the
//! audio thread never allocates.

pub const TRACKS: usize = 8;
pub const PATTERNS: usize = 16;
pub const STEPS_PER_PAGE: usize = 16;
pub const MAX_STEPS: usize = 64;
pub const KNOBS: usize = 8;
pub const NOTES_PER_STEP: usize = 8;
pub const MAX_SECTIONS: usize = 64;
pub const MAX_REPEATS: u8 = 64;
/// A step is a sixteenth note.
pub const STEPS_PER_BEAT: usize = 4;
pub const TICKS_PER_STEP: i64 = 96;

/// The furthest a note can be from its step: anything more is nearer to another.
pub const MIN_NUDGE: i8 = -(TICKS_PER_STEP as i8 / 2) + 1;
pub const MAX_NUDGE: i8 = TICKS_PER_STEP as i8 / 2;
pub const MAX_NOTE_TICKS: u16 = (MAX_STEPS as i64 * TICKS_PER_STEP) as u16;

pub const MIN_TEMPO: f64 = 20.0;
pub const MAX_TEMPO: f64 = 300.0;
pub const DEFAULT_TEMPO: f64 = 120.0;
/// The share of two steps that the first one takes, in percent.
pub const MIN_SWING: f64 = 50.0;
pub const MAX_SWING: f64 = 75.0;

pub const MIDI_MAX: u8 = 127;
pub const CHANNELS: u8 = 16;
pub const DEFAULT_KEY: u8 = 60;
pub const DEFAULT_VELOCITY: u8 = 100;
/// Filter cutoff and resonance, envelope times, then the effect sends: the
/// controllers that MIDI synths most often assign to these.
pub const DEFAULT_CONTROLLERS: [u8; KNOBS] = [74, 71, 73, 72, 75, 91, 93, 1];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Note {
    pub key: u8,
    pub velocity: u8,
    /// Ticks early (negative) or late.
    pub nudge: i8,
    pub ticks: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    notes: [Note; NOTES_PER_STEP],
    count: u8,
    /// Knob values stored on this step alone.
    pub locks: [Option<u8>; KNOBS],
}

impl Step {
    pub fn notes(&self) -> &[Note] {
        &self.notes[..self.count as usize]
    }

    pub fn notes_mut(&mut self) -> &mut [Note] {
        &mut self.notes[..self.count as usize]
    }

    /// Adds a note, or replaces the one with the same key. A full step stays as it is.
    pub fn put(&mut self, note: Note) {
        if let Some(same) = self.notes_mut().iter_mut().find(|n| n.key == note.key) {
            *same = note;
        } else if (self.count as usize) < NOTES_PER_STEP {
            self.notes[self.count as usize] = note;
            self.count += 1;
        }
    }

    pub fn clear_notes(&mut self) {
        self.notes = Default::default();
        self.count = 0;
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0 && self.locks.iter().all(Option::is_none)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackPattern {
    pub length: u8,
    pub steps: [Step; MAX_STEPS],
}

impl Default for TrackPattern {
    fn default() -> Self {
        Self {
            length: STEPS_PER_PAGE as u8,
            steps: [Step::default(); MAX_STEPS],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pattern {
    pub tracks: [TrackPattern; TRACKS],
}

impl Pattern {
    /// The pattern ends with its longest track.
    pub fn ticks(&self) -> i64 {
        let longest = self.tracks.iter().map(|t| t.length).max().unwrap_or(1);
        i64::from(longest) * TICKS_PER_STEP
    }

    pub fn is_empty(&self) -> bool {
        self.tracks
            .iter()
            .all(|track| track.steps.iter().all(Step::is_empty))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Knob {
    pub controller: u8,
    /// Unknown until it is first turned, so that opening a project does not
    /// change the sound of a synth.
    pub value: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// 0 to 15.
    pub channel: u8,
    pub muted: bool,
    pub volume: f32,
    pub knobs: [Knob; KNOBS],
}

/// One part of the arrangement: a pattern, and how many times it plays before the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub pattern: u8,
    pub repeats: u8,
}

/// What was selected, and whether the metronome and the arrangement were on, when a
/// project was saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub track: usize,
    pub pattern: usize,
    pub click: bool,
    pub following: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub tempo: f64,
    pub swing: f64,
    pub quantise: bool,
    pub tracks: [Track; TRACKS],
    /// Always `PATTERNS` long.
    pub patterns: Vec<Pattern>,
    /// The order to play patterns in, from beginning to end. At most `MAX_SECTIONS`.
    pub arrangement: Vec<Section>,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            tempo: DEFAULT_TEMPO,
            swing: MIN_SWING,
            quantise: true,
            tracks: std::array::from_fn(|index| Track {
                channel: index as u8,
                muted: false,
                volume: 1.0,
                knobs: DEFAULT_CONTROLLERS.map(|controller| Knob {
                    controller,
                    value: None,
                }),
            }),
            patterns: vec![Pattern::default(); PATTERNS],
            arrangement: Vec::new(),
        }
    }
}
