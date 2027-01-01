//! What the audio thread runs. Nothing here allocates or waits once it is made.

use std::sync::Arc;

use rtrb::Consumer;

use crate::control::{Command, Shared};
use crate::transport::Transport;
use crate::waiting::{Waiting, WaitingList};
use crate::{Action, CAPACITY, Event, Output, OutputKind};

/// An event gives at most two outputs in one block: a note's start and its end.
const OUTPUTS: usize = 2 * CAPACITY;

struct Note {
    number: u8,
    velocity: f32,
    length: f64,
}

struct Change {
    control: u32,
    value: f32,
    length: f64,
}

/// A ramp that a track was given and that is not over.
struct Ramp {
    track: u32,
    control: u32,
    value: f32,
    end: f64,
}

struct Sounding {
    track: u32,
    number: u8,
    end: f64,
    /// The first frame it may end on, as `Player::rendered` counts: even the
    /// shortest note sounds.
    earliest_end: u64,
}

/// The audio thread's half.
pub struct Player {
    commands: Consumer<Command>,
    shared: Arc<Shared>,
    transport: Transport,
    is_playing: bool,
    is_tempo_new: bool,
    /// Frames rendered since it was made.
    rendered: u64,
    changes: WaitingList<Change>,
    notes: WaitingList<Note>,
    ramps: Vec<Ramp>,
    sounding: Vec<Sounding>,
    outputs: Vec<Output>,
}

impl Player {
    pub(crate) fn new(sample_rate: f64, commands: Consumer<Command>, shared: Arc<Shared>) -> Self {
        Self {
            commands,
            shared,
            transport: Transport::new(sample_rate),
            is_playing: false,
            is_tempo_new: false,
            rendered: 0,
            changes: WaitingList::with_capacity(CAPACITY),
            notes: WaitingList::with_capacity(CAPACITY),
            ramps: Vec::with_capacity(CAPACITY),
            sounding: Vec::with_capacity(CAPACITY),
            outputs: Vec::with_capacity(OUTPUTS),
        }
    }

    /// Plays one block, as many frames as `levels` has room for, and answers what
    /// happens in it.
    pub fn render(&mut self, levels: &mut [f32]) -> &[Output] {
        self.outputs.clear();
        self.take_commands();
        if self.is_playing {
            self.play_through(levels.len());
        }
        self.rendered += levels.len() as u64;
        self.shared
            .publish(self.transport.position(), self.is_playing);
        &self.outputs
    }

    /// Takes what had arrived when it was called, so that a busy sender cannot
    /// keep the audio thread here.
    fn take_commands(&mut self) {
        self.is_tempo_new = false;
        for _ in 0..self.commands.slots() {
            if let Ok(command) = self.commands.pop() {
                self.take_command(command);
            }
        }
        if self.is_tempo_new {
            self.fit_ramps_to_tempo();
        }
    }

    fn take_command(&mut self, command: Command) {
        match command {
            Command::Play => {
                self.end_notes(0, |_| true);
                self.ramps.clear();
                self.transport.rewind();
                self.is_playing = true;
            }
            Command::Tempo(tempo) => {
                self.transport.set_tempo(tempo);
                self.is_tempo_new = true;
            }
            Command::Schedule(event) => self.take_event(event),
        }
    }

    fn take_event(&mut self, event: Event) {
        match event.action {
            Action::Note {
                note,
                velocity,
                length,
            } => self.notes.add(
                event.track,
                event.beat,
                Note {
                    number: note,
                    velocity,
                    length,
                },
            ),
            Action::Change {
                control,
                value,
                length,
            } => self.changes.add(
                event.track,
                event.beat,
                Change {
                    control,
                    value,
                    length,
                },
            ),
        }
    }

    fn play_through(&mut self, frames: usize) {
        while let Some(frame) = self.next_frame().filter(|frame| *frame < frames as u64) {
            self.end_due_notes(frame);
            while let Some(change) = self
                .changes
                .take_if(|beat| self.transport.frames_until(beat) <= frame)
            {
                self.start_change(frame, change);
            }
            while let Some(note) = self
                .notes
                .take_if(|beat| self.transport.frames_until(beat) <= frame)
            {
                self.start_note(frame, note);
            }
        }
        self.transport.advance(frames);
        self.ramps
            .retain(|ramp| self.transport.frames_until(ramp.end) > 0);
    }

    /// The next frame on which anything happens, counted from the block's start.
    fn next_frame(&self) -> Option<u64> {
        let ends = self.sounding.iter().map(|note| self.end_frame(note));
        let waiting = self.changes.next_beat().into_iter();
        let waiting = waiting.chain(self.notes.next_beat());
        ends.chain(waiting.map(|beat| self.transport.frames_until(beat)))
            .min()
    }

    fn end_frame(&self, note: &Sounding) -> u64 {
        let earliest = note.earliest_end.saturating_sub(self.rendered);
        self.transport.frames_until(note.end).max(earliest)
    }

    /// The track moves the control evenly from the value it has, so giving it what is
    /// left of a ramp bends the ramp to the new tempo.
    fn fit_ramps_to_tempo(&mut self) {
        for ramp in &self.ramps {
            self.outputs.push(Output {
                frame: 0,
                kind: OutputKind::Change,
                track: ramp.track,
                number: ramp.control,
                value: ramp.value,
                ramp_frames: ramp_frames(self.transport.frames_until(ramp.end)),
            });
        }
    }

    fn start_change(&mut self, frame: u64, event: Waiting<Change>) {
        let Waiting { track, what, .. } = event;
        self.ramps
            .retain(|ramp| (ramp.track, ramp.control) != (track, what.control));
        let mut frames = 0;
        if what.length > 0.0 {
            let end = event.beat + what.length;
            frames = ramp_frames(self.transport.frames_until(end).saturating_sub(frame));
            self.ramps.push(Ramp {
                track,
                control: what.control,
                value: what.value,
                end,
            });
        }
        self.outputs.push(Output {
            frame: frame as u32,
            kind: OutputKind::Change,
            track,
            number: what.control,
            value: what.value,
            ramp_frames: frames,
        });
    }

    fn start_note(&mut self, frame: u64, event: Waiting<Note>) {
        let Waiting { track, what, .. } = event;
        self.end_notes(frame, |sounding| {
            sounding.track == track && sounding.number == what.number
        });
        self.sounding.push(Sounding {
            track,
            number: what.number,
            end: event.beat + what.length,
            earliest_end: self.rendered + frame + 1,
        });
        self.outputs.push(Output {
            frame: frame as u32,
            kind: OutputKind::NoteStart,
            track,
            number: what.number.into(),
            value: what.velocity,
            ramp_frames: 0,
        });
    }

    fn end_due_notes(&mut self, frame: u64) {
        let mut index = 0;
        while index < self.sounding.len() {
            if self.end_frame(&self.sounding[index]) <= frame {
                self.end_note(frame, index);
            } else {
                index += 1;
            }
        }
    }

    fn end_notes(&mut self, frame: u64, is_ended: impl Fn(&Sounding) -> bool) {
        while let Some(index) = self.sounding.iter().position(&is_ended) {
            self.end_note(frame, index);
        }
    }

    fn end_note(&mut self, frame: u64, index: usize) {
        let note = self.sounding.swap_remove(index);
        self.outputs.push(Output {
            frame: frame as u32,
            kind: OutputKind::NoteEnd,
            track: note.track,
            number: note.number.into(),
            value: 0.0,
            ramp_frames: 0,
        });
    }
}

/// 0 would say that there is no ramp, so the shortest is one frame.
fn ramp_frames(frames: u64) -> u32 {
    frames.clamp(1, u32::MAX.into()) as u32
}
