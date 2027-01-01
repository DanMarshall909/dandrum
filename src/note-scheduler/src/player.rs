//! What the audio thread runs. Nothing here allocates or waits once it is made.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use rtrb::Consumer;

use crate::control::{Command, Shared};
use crate::level::Level;
use crate::transport::{Transport, is_at_or_past};
use crate::waiting::{Waiting, WaitingList};
use crate::{ALL_TRACKS, Action, CAPACITY, Event, Output, OutputKind};

/// An event gives at most two outputs in one block: a note's start and its end. In a
/// block that says the fade is over nothing starts, so there is room for that as well.
const OUTPUTS: usize = 2 * CAPACITY;
/// How long Stop takes to silence, and Play to return from a fade without a click.
const FADE_SECONDS: f64 = 0.5;
const RETURN_SECONDS: f64 = 0.005;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Stopped,
    Playing,
    /// After Stop: playback stands still and what sounds is held.
    Fading,
}

/// Where a block lies in the music.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    /// The beat of its first frame.
    pub beat: f64,
    /// 0 while playback stands still.
    pub beats_per_frame: f64,
}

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
    /// The frame it began on, as `Player::rendered` counts.
    start: u64,
    end: f64,
}

struct Sounding {
    track: u32,
    number: u8,
    velocity: f32,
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
    state: State,
    level: Level,
    fade_frames: u64,
    return_frames: u64,
    /// Whether what is left of each ramp is to be given to the tracks.
    are_ramps_due: bool,
    /// Whether the tracks have been made anew and hold no note.
    are_notes_due: bool,
    /// Frames rendered since it was made, and those before the last block.
    rendered: u64,
    block_start: u64,
    changes: WaitingList<Change>,
    notes: WaitingList<Note>,
    ramps: Vec<Ramp>,
    sounding: Vec<Sounding>,
    /// No sounding note ends before this frame of the block. Kept, as looking through
    /// them all on every frame would take long with many.
    next_end: u64,
    outputs: Vec<Output>,
    clock: Clock,
}

impl Player {
    pub(crate) fn new(sample_rate: f64, commands: Consumer<Command>, shared: Arc<Shared>) -> Self {
        let mut player = Self {
            commands,
            shared,
            transport: Transport::new(sample_rate),
            state: State::Stopped,
            level: Level::FULL,
            fade_frames: 0,
            return_frames: 0,
            are_ramps_due: false,
            are_notes_due: false,
            rendered: 0,
            block_start: 0,
            changes: WaitingList::with_capacity(CAPACITY),
            notes: WaitingList::with_capacity(CAPACITY),
            ramps: Vec::with_capacity(CAPACITY),
            sounding: Vec::with_capacity(CAPACITY),
            next_end: 0,
            outputs: Vec::with_capacity(OUTPUTS),
            clock: Clock::default(),
        };
        player.set_sample_rate(sample_rate);
        player
    }

    /// Goes on at another rate from the next block on, with everything on its beat. For when a
    /// sound card takes the place of another. The tracks are made anew for that, so that notes
    /// which sound are started once more.
    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.transport.set_sample_rate(sample_rate);
        self.fade_frames = (FADE_SECONDS * sample_rate).round() as u64;
        self.return_frames = (RETURN_SECONDS * sample_rate).round() as u64;
        self.are_notes_due = true;
        self.are_ramps_due = true; // what is left of a ramp is another number of frames
    }

    /// Plays one block, as many frames as `levels` has room for. Answers what happens
    /// in it, in order, and fills in what each frame is to be multiplied by.
    pub fn render(&mut self, levels: &mut [f32]) -> &[Output] {
        self.outputs.clear();
        if self.state == State::Stopped {
            // After a fade: the host has reset its tracks since the last block.
            self.level = Level::FULL;
        }
        self.take_commands();
        self.clock = self.find_clock();
        match self.state {
            State::Stopped => {}
            State::Playing => self.play_through(levels.len()),
            State::Fading => self.fade_through(levels.len()),
        }
        self.level.fill(levels);
        self.block_start = self.rendered;
        self.rendered += levels.len() as u64;
        self.shared
            .publish(self.transport.position(), self.state == State::Playing);
        &self.outputs
    }

    /// Where the block that was rendered last lies.
    pub fn clock(&self) -> Clock {
        self.clock
    }

    fn find_clock(&self) -> Clock {
        let is_playing = self.state == State::Playing;
        Clock {
            beat: self.transport.position(),
            beats_per_frame: if is_playing {
                self.transport.beats_per_frame()
            } else {
                0.0
            },
        }
    }

    /// Takes what had arrived when it was called, so that a busy sender cannot
    /// keep the audio thread here.
    fn take_commands(&mut self) {
        for _ in 0..self.commands.slots() {
            if let Ok(command) = self.commands.pop() {
                self.take_command(command);
            }
        }
        if std::mem::take(&mut self.are_ramps_due) {
            self.give_ramps();
        }
        if std::mem::take(&mut self.are_notes_due) && self.state == State::Playing {
            self.give_notes();
        }
    }

    /// Gives what is left of every ramp once more with the next block, for a track that has been
    /// made anew and has its controls where they were.
    pub fn repeat_ramps(&mut self) {
        self.are_ramps_due = true;
    }

    /// Forgets the ramp of a control that something else has moved on a frame of the last block,
    /// such as a hand, and that is its own from then on. A ramp that began after it goes on.
    pub fn take_over(&mut self, track: u32, control: u32, frame: u32) {
        let moved = self.block_start + u64::from(frame);
        self.end_ramps(|ramp| {
            (ramp.track, ramp.control) == (track, control) && ramp.start <= moved
        });
    }

    fn give_notes(&mut self) {
        for note in &self.sounding {
            self.outputs.push(Output {
                frame: 0,
                kind: OutputKind::NoteStart,
                track: note.track,
                number: note.number.into(),
                value: note.velocity,
                ramp_frames: 0,
            });
        }
    }

    fn take_command(&mut self, command: Command) {
        match command {
            Command::Play => {
                self.end_notes(0, |_| true);
                self.stop_ramps();
                self.transport.rewind();
                self.level.move_to(1.0, self.return_frames);
                self.state = State::Playing;
            }
            Command::Stop => {
                self.clear(ALL_TRACKS, 0.0);
                self.stop_ramps();
                if self.state == State::Playing {
                    self.level.move_to(0.0, self.fade_frames);
                    self.state = State::Fading;
                }
            }
            Command::Clear { track, from } => self.clear(track, from),
            Command::Tempo(tempo) => {
                self.transport.set_tempo(tempo);
                self.are_ramps_due = true;
            }
            Command::Schedule(event) => self.take_event(event),
        }
    }

    fn take_event(&mut self, event: Event) {
        let Event { track, beat, .. } = event;
        match event.action {
            Action::Note {
                note: number,
                velocity,
                length,
            } => {
                let note = Note {
                    number,
                    velocity,
                    length,
                };
                self.notes.add(track, beat, note);
            }
            Action::Change {
                control,
                value,
                length,
            } => {
                let change = Change {
                    control,
                    value,
                    length,
                };
                self.changes.add(track, beat, change);
            }
        }
    }

    fn clear(&mut self, track: u32, from: f64) {
        let is_cleared =
            |on: u32, beat: f64| (track == ALL_TRACKS || track == on) && is_at_or_past(beat, from);
        let dropped = self
            .notes
            .drop_where(|event| is_cleared(event.track, event.beat))
            + self
                .changes
                .drop_where(|event| is_cleared(event.track, event.beat));
        self.shared.release(dropped);
    }

    fn fade_through(&mut self, frames: usize) {
        let over = self.level.frames_left();
        if over < frames as u64 {
            self.end_notes(over, |_| true);
            self.outputs.push(Output {
                frame: over as u32,
                kind: OutputKind::FadeOver,
                track: ALL_TRACKS,
                number: 0,
                value: 0.0,
                ramp_frames: 0,
            });
            self.transport.rewind();
            self.state = State::Stopped;
        }
    }

    fn play_through(&mut self, frames: usize) {
        self.find_next_end();
        loop {
            let frame = self.next_frame();
            if frame >= frames as u64 {
                break;
            }
            if self.next_end <= frame {
                self.end_due_notes(frame);
                self.find_next_end();
            }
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
        let before = self.ramps.len();
        self.ramps
            .retain(|ramp| self.transport.frames_until(ramp.end) > 0);
        self.shared.release(before - self.ramps.len());
    }

    /// The beat an event's length counts from: its own, or for one that came after its
    /// frame had been rendered, which is counted as late, the beat it happens on.
    fn start_beat(&self, beat: f64, late: &AtomicU64) -> f64 {
        if self.transport.has_passed(beat) {
            late.fetch_add(1, Relaxed);
            self.transport.position()
        } else {
            beat
        }
    }

    /// The next frame on which anything may happen, counted from the block's start.
    fn next_frame(&self) -> u64 {
        let changes = self.changes.next_beat().into_iter();
        changes
            .chain(self.notes.next_beat())
            .map(|beat| self.transport.frames_until(beat))
            .fold(self.next_end, u64::min)
    }

    fn find_next_end(&mut self) {
        let ends = self.sounding.iter().map(|note| self.end_frame(note));
        self.next_end = ends.min().unwrap_or(u64::MAX);
    }

    fn end_frame(&self, note: &Sounding) -> u64 {
        let earliest = note.earliest_end.saturating_sub(self.rendered);
        self.transport.frames_until(note.end).max(earliest)
    }

    /// The track moves the control evenly from the value it has, so giving it what is
    /// left of a ramp bends the ramp to the new tempo.
    fn give_ramps(&mut self) {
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
        let Waiting {
            track, beat, what, ..
        } = event;
        let late = if what.length > 0.0 {
            &self.shared.late_ramps
        } else {
            &self.shared.late_changes
        };
        let start = self.start_beat(beat, late);
        self.end_ramps(|ramp| (ramp.track, ramp.control) == (track, what.control));
        let mut frames = 0;
        if what.length > 0.0 {
            let end = start + what.length;
            frames = ramp_frames(self.transport.frames_until(end).saturating_sub(frame));
            self.ramps.push(Ramp {
                track,
                control: what.control,
                value: what.value,
                start: self.rendered + frame,
                end,
            });
        } else {
            self.shared.release(1);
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
        let Waiting {
            track, beat, what, ..
        } = event;
        let start = self.start_beat(beat, &self.shared.late_notes);
        self.end_notes(frame, |sounding| {
            sounding.track == track && sounding.number == what.number
        });
        let note = Sounding {
            track,
            number: what.number,
            velocity: what.velocity,
            end: start + what.length,
            earliest_end: self.rendered + frame + 1,
        };
        self.next_end = self.next_end.min(self.end_frame(&note));
        self.sounding.push(note);
        self.outputs.push(Output {
            frame: frame as u32,
            kind: OutputKind::NoteStart,
            track,
            number: what.number.into(),
            value: what.velocity,
            ramp_frames: 0,
        });
    }

    /// Tells the tracks to leave every control that is on a ramp where it is.
    fn stop_ramps(&mut self) {
        for ramp in &self.ramps {
            self.outputs.push(Output {
                frame: 0,
                kind: OutputKind::RampEnd,
                track: ramp.track,
                number: ramp.control,
                value: 0.0,
                ramp_frames: 0,
            });
        }
        self.end_ramps(|_| true);
    }

    /// Forgets ramps that are over, or that another change takes the place of.
    fn end_ramps(&mut self, is_ended: impl Fn(&Ramp) -> bool) {
        let before = self.ramps.len();
        self.ramps.retain(|ramp| !is_ended(ramp));
        self.shared.release(before - self.ramps.len());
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
        self.shared.release(1);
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

/// 0 would say that there is no ramp, so the shortest is one frame. The longest, over
/// twelve hours at 48 kHz, still fits the `int` that a C++ host counts frames in.
fn ramp_frames(frames: u64) -> u32 {
    frames.clamp(1, i32::MAX as u64) as u32
}
