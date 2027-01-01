//! What is handed over, and what comes back on its frame.

/// Stands for every track where one is asked for, so no event can be on it.
pub const ALL_TRACKS: u32 = u32::MAX;

const HIGHEST_NOTE: u8 = 127;

/// Something that should happen on a beat counted from Play. Tracks and controls
/// are numbers here; their names belong to the host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub track: u32,
    pub beat: f64,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// A velocity above 0 and up to 1, and a length in beats above 0.
    Note {
        note: u8,
        velocity: f32,
        length: f64,
    },
    /// Moves a control to a value: as a knob does, or evenly over a length in beats.
    /// A length of 0 is no ramp.
    Change {
        control: u32,
        value: f32,
        length: f64,
    },
}

impl Event {
    pub(crate) fn is_valid(&self) -> bool {
        let is_action_valid = match self.action {
            Action::Note {
                note,
                velocity,
                length,
            } => {
                note <= HIGHEST_NOTE
                    && velocity > 0.0
                    && velocity <= 1.0
                    && length.is_finite()
                    && length > 0.0
            }
            Action::Change { value, length, .. } => {
                value.is_finite() && length.is_finite() && length >= 0.0
            }
        };
        self.track != ALL_TRACKS && self.beat.is_finite() && self.beat >= 0.0 && is_action_valid
    }
}

/// The numbers match `note_scheduler::OutputKind` in the C++ header.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutputKind {
    NoteEnd = 0,
    NoteStart = 1,
    Change = 2,
    /// The fade after Stop is over: reset every track before the next block, or its
    /// tails come back with the level. It concerns no track of its own.
    FadeOver = 3,
    /// A control that is under way on a ramp stays where it is from this frame on.
    RampEnd = 4,
}

/// What happens on one frame of a block. Outputs come in the order they happen.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Output {
    /// Counted from the start of the block.
    pub frame: u32,
    pub kind: OutputKind,
    pub track: u32,
    /// The note or the control.
    pub number: u32,
    /// The velocity of a note that starts, or the value a control moves to.
    pub value: f32,
    /// How long a control moves evenly from the value it has, or 0 to move as a knob
    /// does.
    pub ramp_frames: u32,
}
