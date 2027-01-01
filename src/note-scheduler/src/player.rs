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
    /// Frames rendered since it was made.
    rendered: u64,
    notes: WaitingList<Note>,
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
            rendered: 0,
            notes: WaitingList::with_capacity(CAPACITY),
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
        for _ in 0..self.commands.slots() {
            if let Ok(command) = self.commands.pop() {
                self.take_command(command);
            }
        }
    }

    fn take_command(&mut self, command: Command) {
        match command {
            Command::Play => {
                self.end_notes(0, |_| true);
                self.transport.rewind();
                self.is_playing = true;
            }
            Command::Tempo(tempo) => self.transport.set_tempo(tempo),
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
        }
    }

    fn play_through(&mut self, frames: usize) {
        while let Some(frame) = self.next_frame().filter(|frame| *frame < frames as u64) {
            self.end_due_notes(frame);
            while let Some(note) = self
                .notes
                .take_if(|beat| self.transport.frames_until(beat) <= frame)
            {
                self.start_note(frame, note);
            }
        }
        self.transport.advance(frames);
    }

    /// The next frame on which anything happens, counted from the block's start.
    fn next_frame(&self) -> Option<u64> {
        let ends = self.sounding.iter().map(|note| self.end_frame(note));
        let starts = self.notes.next_beat();
        ends.chain(starts.map(|beat| self.transport.frames_until(beat)))
            .min()
    }

    fn end_frame(&self, note: &Sounding) -> u64 {
        let earliest = note.earliest_end.saturating_sub(self.rendered);
        self.transport.frames_until(note.end).max(earliest)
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
