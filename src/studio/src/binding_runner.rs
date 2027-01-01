//! Plays bindings on the audio thread: from the MIDI of a block to what happens on which
//! frame. It takes no memory, no lock and no time worth naming.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use crate::binding::{Binding, Shaping, Source, Target, When};

/// The most that one block can hold. What is beyond it is left out.
pub const CAPACITY: usize = 1024;
const BEATS_PER_BAR: f64 = 4.0;
const NOTE_OFF: u8 = 0x80;
const NOTE_ON: u8 = 0x90;
const CONTROL: u8 = 0xb0;
const HIGHEST_NOTE: u8 = 127;
/// From here up a value is on.
const ON: f32 = 0.5;
/// A beat this close to a frame is on it.
const FRAME_ERROR: f64 = 1.0e-6;

/// What the host knows a target by.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub track: u32,
    /// Of a control or a named value, or the note to play.
    pub number: u32,
    pub minimum: f32,
    pub maximum: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Midi {
    pub frame: u32,
    pub bytes: [u8; 3],
    /// Set if a binding has it, so that it plays nothing else.
    pub is_bound: bool,
}

/// The numbers match `StudioActionKind` in the C++ header.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActionKind {
    Control = 0,
    NoteStart = 1,
    NoteEnd = 2,
    Level = 3,
    Mute = 4,
    Value = 5,
    Play = 6,
    Stop = 7,
    Tempo = 8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action {
    pub frame: u32,
    pub kind: ActionKind,
    pub track: u32,
    /// The control, the note or the named value.
    pub number: u32,
    pub value: f32,
}

/// Where a block lies in the music.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub frames: u32,
    /// The beat of its first frame.
    pub beat: f64,
    /// 0 while the transport stands still.
    pub beats_per_frame: f64,
}

/// How a binding stands. A runner that takes another's place goes on from it, so that a
/// saved file neither turns a toggle round nor loses what waits for the bar. Only the
/// audio thread changes it.
#[derive(Default)]
struct State {
    /// What a toggle stands at.
    is_toggled: AtomicBool,
    /// Whether the source was on, to tell when it comes on.
    was_on: AtomicBool,
    is_waiting: AtomicBool,
    /// The beat that is waited for and the value for it, as their bits.
    beat: AtomicU64,
    value: AtomicU32,
}

struct Bound {
    binding: Binding,
    place: Place,
    state: Arc<State>,
}

/// How each binding of a runner stands, for the thread that makes the next one.
pub struct Standing(Vec<(Binding, Arc<State>)>);

pub struct Runner {
    bound: Vec<Bound>,
    actions: Vec<Action>,
}

/// Makes a runner. `places` has one for each binding, in order. A binding that `old` has
/// too goes on from how it stands there.
pub fn runner(
    bindings: Vec<Binding>,
    places: &[Place],
    old: Option<&Standing>,
) -> (Standing, Runner) {
    let state_of = |binding: &Binding| {
        let known = old.map_or(&[][..], |old| &old.0);
        let same = known.iter().find(|(other, _)| other == binding);
        same.map_or_else(Arc::default, |(_, state)| Arc::clone(state))
    };
    let standing: Vec<_> = bindings
        .into_iter()
        .map(|binding| {
            let state = state_of(&binding);
            (binding, state)
        })
        .collect();
    let bound = standing
        .iter()
        .zip(places)
        .map(|((binding, state), place)| Bound {
            binding: binding.clone(),
            place: *place,
            state: Arc::clone(state),
        });
    let runner = Runner {
        bound: bound.collect(),
        actions: Vec::with_capacity(CAPACITY),
    };
    (Standing(standing), runner)
}

impl Runner {
    /// What the MIDI of a block, and what has waited for it, make happen in it. The
    /// actions are in order of their frames.
    pub fn render(&mut self, midi: &mut [Midi], block: Block) -> &[Action] {
        self.actions.clear();
        for bound in &self.bound {
            for message in midi.iter_mut() {
                if let Some((key, strength)) = bound.hears(message.bytes) {
                    message.is_bound = true;
                    bound.take_due(Some(message.frame), block, &mut self.actions);
                    bound.move_to(key, strength, message.frame, block, &mut self.actions);
                }
            }
            bound.take_due(None, block, &mut self.actions);
        }
        &self.actions
    }
}

impl Bound {
    /// The key and how far a message moves the source, from 0 to 1, if it is its own.
    fn hears(&self, [status, number, value]: [u8; 3]) -> Option<(u8, f32)> {
        let channel = (status & 0x0f) + 1;
        if self.binding.channel.is_some_and(|only| only != channel) {
            return None;
        }
        let strength = f32::from(value) / 127.0;
        match (self.binding.source, status & 0xf0) {
            (Source::Control(control), CONTROL) if control == number => Some((number, strength)),
            (Source::Note(note), NOTE_ON) if note == number => Some((number, strength)),
            (Source::Note(note), NOTE_OFF) if note == number => Some((number, 0.0)),
            (Source::Keys(low, high), NOTE_ON) if (low..=high).contains(&number) => {
                Some((number, strength))
            }
            (Source::Keys(low, high), NOTE_OFF) if (low..=high).contains(&number) => {
                Some((number, 0.0))
            }
            _ => None,
        }
    }

    fn move_to(&self, key: u8, strength: f32, frame: u32, block: Block, actions: &mut Vec<Action>) {
        if let Source::Keys(low, high) = self.binding.source {
            if let Target::Note { note, .. } = self.binding.target {
                let played = note + (key - low); // both are below 128
                if played <= HIGHEST_NOTE {
                    self.act(frame, strength, u32::from(played), actions);
                }
                return;
            }
            if strength > 0.0 {
                let along = f32::from(key - low) / f32::from(high - low);
                self.arrive(along, frame, block, actions);
            }
            return;
        }
        let is_press = matches!(self.binding.source, Source::Note(_));
        let is_on = if is_press {
            strength > 0.0
        } else {
            strength >= ON
        };
        let was_on = self.state.was_on.swap(is_on, Relaxed);
        let comes_on = is_on && !was_on;
        let mut value = strength;
        for part in &self.binding.through {
            value = match *part {
                Shaping::Toggle if !comes_on => return,
                Shaping::Toggle => {
                    f32::from(u8::from(!self.state.is_toggled.fetch_xor(true, Relaxed)))
                }
                Shaping::Hold => f32::from(u8::from(is_on)),
                Shaping::Curve(power) => value.powf(power),
                // Both read the position, which the target's own range is not laid over.
                Shaping::Range(..) | Shaping::Steps(_) => value,
            };
        }
        // A pad turns something on however softly it is hit.
        if matches!(
            self.binding.target,
            Target::Mute { .. } | Target::Play | Target::Stop
        ) {
            let has_switch = self
                .binding
                .through
                .iter()
                .any(|part| matches!(part, Shaping::Toggle | Shaping::Hold));
            value = f32::from(u8::from(if has_switch { value >= ON } else { is_on }));
            let is_trigger = !matches!(self.binding.target, Target::Mute { .. });
            if is_trigger && (value < ON || !comes_on) {
                return;
            }
        }
        self.arrive(value, frame, block, actions);
    }

    /// Lets a value happen at once, or on the beat or bar that comes next.
    fn arrive(&self, value: f32, frame: u32, block: Block, actions: &mut Vec<Action>) {
        let grid = match self.binding.when {
            When::Beat => 1.0,
            When::Bar => BEATS_PER_BAR,
            When::Now => 0.0,
        };
        if grid == 0.0 || block.beats_per_frame == 0.0 {
            self.state.is_waiting.store(false, Relaxed);
            return self.act(frame, value, self.place.number, actions);
        }
        let now = block.beat + f64::from(frame) * block.beats_per_frame;
        let error = FRAME_ERROR * block.beats_per_frame;
        let beat = ((now - error) / grid).ceil() * grid;
        self.state.beat.store(beat.to_bits(), Relaxed);
        self.state.value.store(value.to_bits(), Relaxed);
        self.state.is_waiting.store(true, Relaxed);
    }

    /// Lets what waits happen if its time is in this block, and before `until` if that is given.
    fn take_due(&self, until: Option<u32>, block: Block, actions: &mut Vec<Action>) {
        if !self.state.is_waiting.load(Relaxed) {
            return;
        }
        let beat = f64::from_bits(self.state.beat.load(Relaxed));
        let value = f32::from_bits(self.state.value.load(Relaxed));
        let frame = if block.beats_per_frame == 0.0 || beat - block.beat > BEATS_PER_BAR {
            0.0 // the transport was stopped or started again: there is nothing left to wait for
        } else {
            ((beat - block.beat) / block.beats_per_frame - FRAME_ERROR)
                .ceil()
                .max(0.0)
        };
        if frame < f64::from(until.unwrap_or(block.frames)) {
            self.state.is_waiting.store(false, Relaxed);
            self.act(frame as u32, value, self.place.number, actions);
        }
    }

    fn act(&self, frame: u32, value: f32, number: u32, actions: &mut Vec<Action>) {
        let (kind, number) = match self.binding.target {
            Target::Control { .. } => (ActionKind::Control, number),
            Target::Note { .. } if value > 0.0 => (ActionKind::NoteStart, number),
            Target::Note { .. } => (ActionKind::NoteEnd, number),
            Target::Level { .. } => (ActionKind::Level, 0),
            Target::Mute { .. } => (ActionKind::Mute, 0),
            Target::Value { .. } => (ActionKind::Value, number),
            Target::Play => (ActionKind::Play, 0),
            Target::Stop => (ActionKind::Stop, 0),
            Target::Tempo => (ActionKind::Tempo, 0),
        };
        let action = Action {
            frame,
            kind,
            track: self.place.track,
            number,
            value: self.laid_out(value),
        };
        // In its place among the frames, after what is there already.
        let after = actions.iter().rposition(|other| other.frame <= frame);
        if actions.len() < CAPACITY {
            actions.insert(after.map_or(0, |index| index + 1), action);
        }
    }

    /// The value in the target's own terms.
    fn laid_out(&self, value: f32) -> f32 {
        let Place {
            minimum, maximum, ..
        } = self.place;
        let is_named = matches!(self.binding.target, Target::Value { .. });
        let (from, to, along) = match (self.binding.through.last(), &self.binding.target) {
            (Some(Shaping::Range(from, to)), _) => (*from, *to, value),
            (Some(Shaping::Steps(steps)), _) => {
                let step = ((value * *steps as f32) as u32).min(steps - 1);
                if is_named {
                    return (step + 1) as f32;
                }
                // The first step is the least the target has, and the last the most.
                (minimum, maximum, step as f32 / (steps - 1) as f32)
            }
            (_, Target::Control { .. } | Target::Tempo) => (minimum, maximum, value),
            _ => return value,
        };
        let laid = from + along * (to - from);
        if is_named {
            laid
        } else {
            laid.clamp(minimum, maximum)
        }
    }
}
