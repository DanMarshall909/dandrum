//! Plays, records and edits a `Song`. It takes MIDI and commands, and returns
//! timed events for each track. Nothing here allocates once it is created.

use crate::midi::*;
use crate::pattern::*;

const KEYS: usize = MIDI_MAX as usize + 1;
const TICKS_PER_BEAT: i64 = TICKS_PER_STEP * STEPS_PER_BEAT as i64;
const TICKS_PER_BAR: i64 = TICKS_PER_BEAT * 4;
/// Of the ticks in two steps, swing is the percentage given to the first.
const TICKS_PER_SWING_PERCENT: f64 = (2 * TICKS_PER_STEP) as f64 / 100.0;
const MAX_VOICES: usize = 128;
const BEND_CENTRE: [u8; 2] = [0, 64];
const PEDAL_DOWN: u8 = 64;
const MAX_EARLY: usize = 32;
/// How long a knob keeps recording its value after it last moved.
const STEPS_RECORDED_AFTER_TURN: u8 = STEPS_PER_BEAT as u8;
/// Keeps rounding errors from moving a tick to the next frame.
const FRAME_TOLERANCE: f64 = 1.0e-6;

/// `track` of the metronome's events.
pub const CLICK_TRACK: u8 = TRACKS as u8;
/// `knob` of an event that no knob sent.
pub const NO_KNOB: u8 = u8::MAX;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Event {
    pub frame: u32,
    pub track: u8,
    /// Which knob sent this controller, or `NO_KNOB`.
    pub knob: u8,
    /// A MIDI message. For `CLICK_TRACK` the first byte is 1 at the start of a bar.
    pub bytes: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MidiInput {
    pub frame: u32,
    pub bytes: [u8; 3],
}

#[derive(Clone, Copy)]
struct Voice {
    track: u8,
    channel: u8,
    key: u8,
    ticks_left: u16,
}

/// Where a message went, so that its end can go there too.
#[derive(Clone, Copy, PartialEq)]
struct Target {
    track: u8,
    channel: u8,
}

/// A key being recorded, whose length is not known yet.
#[derive(Clone, Copy)]
struct Recording {
    track: u8,
    step: u8,
    ticks: u16,
}

/// A note recorded ahead of its step. It was heard when it was played, so the
/// sequencer leaves it out the first time.
#[derive(Clone, Copy)]
struct Early {
    track: u8,
    key: u8,
    step: i64,
}

#[derive(Clone, Copy)]
struct Turn {
    value: u8,
    steps_left: u8,
}

/// The pattern before the last change, for undo.
struct Before {
    pattern: usize,
    contents: Box<Pattern>,
    is_set: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Starts from the first step.
    Play,
    Stop,
    ToggleRecord,
    SelectTrack(usize),
    SelectPattern(usize),
    ToggleStep(usize),
    /// Chooses a step for knobs and keys to edit.
    EditStep(Option<usize>),
    SetLength(usize),
    ClearTrack,
    ClearPattern,
    Undo,
    ToggleMute(usize),
    SetTempo(f64),
    SetSwing(f64),
    SetQuantise(bool),
    SetClick(bool),
    SetChannel(usize, u8),
    SetVolume(usize, f32),
    SetController(usize, u8),
    LearnController(Option<usize>),
    TurnKnob(usize, u8),
    /// Removes a knob's stored values from the selected track.
    ClearKnob(usize),
    /// Empties the step being edited and moves on.
    Rest,
    /// These two change every note of the step being edited.
    SetStepVelocity(u8),
    SetStepTicks(u16),
    /// Whether Play goes through the arrangement and stops at its end.
    FollowArrangement(bool),
    /// Adds the selected pattern to the end of the arrangement, or one more play
    /// of it when it is the last section already.
    AddSection,
    ClearArrangement,
}

/// What follows the loop that is playing.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    /// The same pattern again.
    Loop,
    /// A pattern chosen by hand.
    Chosen(usize),
    Section(usize),
    /// The arrangement is over.
    End,
}

pub struct Sequencer {
    song: Song,
    playing: bool,
    recording: bool,
    click: bool,
    track: usize,
    pattern: usize,
    queued: Option<usize>,
    /// Whether the arrangement decides what plays next.
    following: bool,
    /// The section that is playing, and how many plays of it are left after this one.
    section: Option<usize>,
    repeats_left: u8,
    editing: Option<usize>,
    learning: Option<usize>,
    /// The next tick to play, counted from the start of the pattern.
    tick: i64,
    /// Ticks until then.
    wait: f64,
    current_step: [usize; TRACKS],
    voices: [Option<Voice>; MAX_VOICES],
    /// Where each key was pressed.
    held: [Option<Target>; KEYS],
    /// Where the pedal is down and the pitch is bent.
    pedal: Option<Target>,
    bend: Option<Target>,
    recorded: [Option<Recording>; KEYS],
    early: [Option<Early>; MAX_EARLY],
    turns: [Option<Turn>; KNOBS],
    sent: [[Option<u8>; KNOBS]; TRACKS],
    last_key: [u8; TRACKS],
    before: Before,
    events: Vec<Event>,
    /// The events have been read, so the next one starts a new list.
    events_read: bool,
}

impl Sequencer {
    pub fn new(mut song: Song) -> Self {
        song.patterns.resize(PATTERNS, Pattern::default());
        song.arrangement.truncate(MAX_SECTIONS);
        // Room for every section now, so that adding one never asks for memory.
        song.arrangement
            .reserve_exact(MAX_SECTIONS - song.arrangement.len());
        Self {
            song,
            playing: false,
            recording: false,
            click: false,
            track: 0,
            pattern: 0,
            queued: None,
            following: false,
            section: None,
            repeats_left: 0,
            editing: None,
            learning: None,
            tick: 0,
            wait: 0.0,
            current_step: [0; TRACKS],
            voices: [None; MAX_VOICES],
            held: [None; KEYS],
            pedal: None,
            bend: None,
            recorded: [None; KEYS],
            early: [None; MAX_EARLY],
            turns: [None; KNOBS],
            sent: [[None; KNOBS]; TRACKS],
            last_key: [DEFAULT_KEY; TRACKS],
            before: Before {
                pattern: 0,
                contents: Box::default(),
                is_set: false,
            },
            events: Vec::with_capacity(MAX_EVENTS),
            events_read: true,
        }
    }

    /// Opens a song where it was saved.
    pub fn open(song: Song, place: Place) -> Self {
        Self {
            track: place.track.min(TRACKS - 1),
            pattern: place.pattern.min(PATTERNS - 1),
            click: place.click,
            following: place.following,
            ..Self::new(song)
        }
    }

    pub fn place(&self) -> Place {
        Place {
            track: self.track,
            pattern: self.pattern,
            click: self.click,
            following: self.following,
        }
    }

    pub fn song(&self) -> &Song {
        &self.song
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn is_recording(&self) -> bool {
        self.recording
    }
    pub fn click(&self) -> bool {
        self.click
    }
    pub fn track(&self) -> usize {
        self.track
    }
    pub fn pattern(&self) -> usize {
        self.pattern
    }
    pub fn queued(&self) -> Option<usize> {
        self.queued
    }
    pub fn is_following(&self) -> bool {
        self.following
    }
    /// The section of the arrangement that is playing.
    pub fn section(&self) -> Option<usize> {
        self.section
    }
    pub fn editing(&self) -> Option<usize> {
        self.editing
    }
    pub fn learning(&self) -> Option<usize> {
        self.learning
    }
    pub fn can_undo(&self) -> bool {
        self.before.is_set
    }
    pub fn current_step(&self, track: usize) -> Option<usize> {
        self.playing.then(|| self.current_step[track])
    }
    pub fn beats(&self) -> f64 {
        (self.tick as f64 - self.wait).max(0.0) / TICKS_PER_BEAT as f64
    }
    /// What a knob is set to now: its stored value on the step that is being
    /// edited or played, or its own value.
    pub fn knob_value(&self, knob: usize) -> Option<u8> {
        let step = self.editing.or(self.current_step(self.track));
        step.and_then(|step| self.track_pattern().steps[step].locks[knob])
            .or(self.song.tracks[self.track].knobs[knob].value)
    }

    fn track_pattern(&self) -> &TrackPattern {
        &self.song.patterns[self.pattern].tracks[self.track]
    }
    fn track_pattern_mut(&mut self) -> &mut TrackPattern {
        &mut self.song.patterns[self.pattern].tracks[self.track]
    }
    fn is_live_recording(&self) -> bool {
        self.playing && self.recording
    }

    // ---- Commands. Values out of range are ignored or limited. ----

    pub fn command(&mut self, command: Command) {
        match command {
            Command::Play => self.play(),
            Command::Stop => self.stop(),
            Command::ToggleRecord => self.toggle_record(),
            Command::SelectTrack(track) if track < TRACKS => {
                self.finish_recorded_keys();
                self.track = track;
                self.turns = [None; KNOBS];
                self.learning = None;
                self.limit_editing();
            }
            Command::SelectPattern(pattern) if pattern < PATTERNS => self.select_pattern(pattern),
            Command::ToggleStep(step) if step < MAX_STEPS => self.toggle_step(step),
            Command::EditStep(step) if step.is_none_or(|step| step < MAX_STEPS) => {
                if step.is_some() && self.editing.is_none() {
                    self.remember();
                }
                self.editing = step;
                self.limit_editing();
            }
            Command::SetLength(length) => {
                self.track_pattern_mut().length = length.clamp(1, MAX_STEPS) as u8;
                self.limit_editing();
            }
            Command::ClearTrack => {
                self.remember();
                self.track_pattern_mut().steps = [Step::default(); MAX_STEPS];
            }
            Command::ClearPattern => {
                self.remember();
                for track in &mut self.song.patterns[self.pattern].tracks {
                    track.steps = [Step::default(); MAX_STEPS];
                }
            }
            Command::Undo => self.undo(),
            Command::ToggleMute(track) if track < TRACKS => {
                self.song.tracks[track].muted ^= true;
                if self.song.tracks[track].muted {
                    self.end_voices(0, |voice| usize::from(voice.track) == track);
                }
            }
            Command::SetTempo(tempo) if tempo.is_finite() => {
                self.song.tempo = tempo.clamp(MIN_TEMPO, MAX_TEMPO);
            }
            Command::SetSwing(swing) if swing.is_finite() => {
                self.song.swing = swing.clamp(MIN_SWING, MAX_SWING);
            }
            Command::SetQuantise(on) => self.song.quantise = on,
            Command::SetClick(on) => self.click = on,
            Command::SetChannel(track, channel) if track < TRACKS && channel < CHANNELS => {
                self.song.tracks[track].channel = channel;
                self.sent[track] = [None; KNOBS];
            }
            Command::SetVolume(track, volume) if track < TRACKS && volume.is_finite() => {
                self.song.tracks[track].volume = volume.clamp(0.0, 1.0);
            }
            Command::SetController(knob, number) if knob < KNOBS && number <= MIDI_MAX => {
                // A knob that has the number takes the old one of this knob.
                let knobs = &mut self.song.tracks[self.track].knobs;
                let old = knobs[knob].controller;
                for other in knobs.iter_mut().filter(|k| k.controller == number) {
                    other.controller = old;
                }
                knobs[knob].controller = number;
                self.sent[self.track] = [None; KNOBS];
                self.learning = None;
            }
            Command::LearnController(knob) if knob.is_none_or(|knob| knob < KNOBS) => {
                self.learning = knob;
            }
            Command::TurnKnob(knob, value) if knob < KNOBS => {
                self.turn(knob, value.min(MIDI_MAX), 0);
            }
            Command::ClearKnob(knob) if knob < KNOBS => {
                self.remember();
                self.turns[knob] = None;
                for step in &mut self.track_pattern_mut().steps {
                    step.locks[knob] = None;
                }
            }
            Command::Rest => {
                if let Some(step) = self.editing {
                    self.track_pattern_mut().steps[step] = Step::default();
                    self.advance();
                }
            }
            Command::SetStepVelocity(velocity) => {
                self.change_edited_notes(|note| note.velocity = velocity.clamp(1, MIDI_MAX));
            }
            Command::SetStepTicks(ticks) => {
                self.change_edited_notes(|note| note.ticks = ticks.clamp(1, MAX_NOTE_TICKS));
            }
            Command::FollowArrangement(following) => {
                self.following = following;
                if !following {
                    self.section = None;
                }
            }
            Command::AddSection => self.add_section(),
            Command::ClearArrangement => {
                self.song.arrangement.clear();
                self.section = None;
            }
            _ => {}
        }
    }

    fn play(&mut self) {
        self.end_voices(0, |_| true);
        self.finish_recorded_keys();
        self.rewind();
        self.sent = [[None; KNOBS]; TRACKS];
        self.playing = true;
        self.section = None;
        if self.following && !self.song.arrangement.is_empty() {
            // The arrangement decides what follows, not a pattern chosen before.
            self.queued = None;
            self.start_section(0);
        }
        if self.recording {
            self.editing = None;
        }
    }

    fn rewind(&mut self) {
        self.tick = 0;
        self.wait = 0.0;
        self.current_step = [0; TRACKS];
        self.early = [None; MAX_EARLY];
    }

    fn stop(&mut self) {
        self.stop_at(0);
    }

    fn stop_at(&mut self, frame: u32) {
        self.section = None;
        self.end_voices(frame, |_| true);
        self.finish_recorded_keys();
        self.rewind();
        self.turns = [None; KNOBS];
        if self.playing {
            // Keys pressed next must not overwrite steps.
            self.recording = false;
        }
        self.playing = false;
        if let Some(pattern) = self.queued.take() {
            self.pattern = pattern;
        }
        self.limit_editing();
    }

    fn toggle_record(&mut self) {
        self.finish_recorded_keys();
        self.turns = [None; KNOBS];
        self.recording ^= true;
        if self.recording {
            self.remember();
            self.editing = if self.playing {
                None
            } else {
                self.editing.or(Some(0))
            };
        } else {
            self.editing = None;
        }
    }

    fn add_section(&mut self) {
        let pattern = self.pattern as u8;
        let sections = &mut self.song.arrangement;
        let count = sections.len();
        let last = sections
            .last_mut()
            .filter(|last| last.pattern == pattern && last.repeats < MAX_REPEATS);
        if let Some(last) = last {
            last.repeats += 1;
            // The section may be the one that is playing.
            if self.section == Some(count - 1) {
                self.repeats_left += 1;
            }
        } else if count < MAX_SECTIONS {
            sections.push(Section {
                pattern,
                repeats: 1,
            });
        }
    }

    fn start_section(&mut self, index: usize) {
        let section = self.song.arrangement[index];
        self.section = Some(index);
        self.repeats_left = section.repeats.max(1) - 1;
        let pattern = usize::from(section.pattern).min(PATTERNS - 1);
        if pattern != self.pattern {
            self.switch_pattern(pattern);
        }
    }

    /// What plays when this loop ends.
    fn next(&self) -> Next {
        if let Some(pattern) = self.queued {
            return Next::Chosen(pattern);
        }
        let sections = self.song.arrangement.len();
        if !self.following || sections == 0 {
            return Next::Loop;
        }
        match self.section {
            None => Next::Section(0),
            Some(_) if self.repeats_left > 0 => Next::Loop,
            Some(section) if section + 1 < sections => Next::Section(section + 1),
            Some(_) => Next::End,
        }
    }

    /// Whether the pattern that is playing goes round again, so that its first
    /// step may start early.
    fn loops_on(&self) -> bool {
        match self.next() {
            Next::Loop => true,
            Next::Section(index) => {
                usize::from(self.song.arrangement[index].pattern) == self.pattern
            }
            Next::Chosen(_) | Next::End => false,
        }
    }

    fn select_pattern(&mut self, pattern: usize) {
        if self.playing {
            // The musician takes over from the arrangement.
            self.following = false;
            self.section = None;
            self.queued = (pattern != self.pattern).then_some(pattern);
        } else {
            self.switch_pattern(pattern);
        }
    }

    fn switch_pattern(&mut self, pattern: usize) {
        self.finish_recorded_keys();
        self.pattern = pattern;
        self.early = [None; MAX_EARLY];
        if self.recording {
            self.remember();
        }
        self.limit_editing();
    }

    fn toggle_step(&mut self, index: usize) {
        self.remember();
        let key = self.last_key[self.track];
        let step = &mut self.track_pattern_mut().steps[index];
        if step.notes().is_empty() {
            step.put(Note {
                key,
                velocity: DEFAULT_VELOCITY,
                nudge: 0,
                ticks: TICKS_PER_STEP as u16,
            });
        } else {
            *step = Step::default();
        }
    }

    fn change_edited_notes(&mut self, change: impl Fn(&mut Note)) {
        if let Some(step) = self.editing {
            self.track_pattern_mut().steps[step]
                .notes_mut()
                .iter_mut()
                .for_each(change);
        }
    }

    fn limit_editing(&mut self) {
        let last = usize::from(self.track_pattern().length) - 1;
        self.editing = self.editing.map(|step| step.min(last));
    }

    fn advance(&mut self) {
        let length = usize::from(self.track_pattern().length);
        self.editing = self.editing.map(|step| (step + 1) % length);
    }

    fn remember(&mut self) {
        self.before.pattern = self.pattern;
        *self.before.contents = self.song.patterns[self.pattern];
        self.before.is_set = true;
    }

    /// Exchanges the two, so that a second undo is a redo.
    fn undo(&mut self) {
        if self.before.is_set {
            self.recorded = [None; KEYS];
            std::mem::swap(
                &mut *self.before.contents,
                &mut self.song.patterns[self.before.pattern],
            );
            self.limit_editing();
        }
    }

    // ---- Events ----

    fn push(&mut self, event: Event) {
        if self.events_read {
            self.events.clear();
            self.events_read = false;
        }
        let ends_note = event.track != CLICK_TRACK && event.bytes[0] & STATUS_MASK == NOTE_OFF;
        let limit = if ends_note {
            MAX_EVENTS
        } else {
            MAX_EVENTS - EVENTS_KEPT_FOR_ENDS
        };
        if self.events.len() < limit {
            self.events.push(event);
        }
    }

    fn target(&self, track: usize) -> Target {
        Target {
            track: track as u8,
            channel: self.song.tracks[track].channel,
        }
    }

    fn send(&mut self, frame: u32, place: Target, status: u8, data: [u8; 2]) {
        self.push(Event {
            frame,
            track: place.track,
            knob: NO_KNOB,
            bytes: [status | place.channel, data[0], data[1]],
        });
    }

    /// Sends a message to the selected track. The pedal and the pitch bend are
    /// released where they were pressed, if that is somewhere else.
    fn pass_on(&mut self, frame: u32, status: u8, data: [u8; 2]) {
        let here = self.target(self.track);
        let (pressed, at_rest, is_rest) = match (status, data[0]) {
            (CONTROL_CHANGE, SUSTAIN) => (&mut self.pedal, [SUSTAIN, 0], data[1] < PEDAL_DOWN),
            (PITCH_BEND, _) => (&mut self.bend, BEND_CENTRE, data == BEND_CENTRE),
            _ => return self.send(frame, here, status, data),
        };
        let before = std::mem::replace(pressed, (!is_rest).then_some(here));
        let elsewhere = before.filter(|place| *place != here);
        if let Some(place) = elsewhere {
            self.send(frame, place, status, at_rest);
        }
        if !is_rest || elsewhere.is_none() {
            self.send(frame, here, status, data);
        }
    }

    fn send_knob(&mut self, frame: u32, track: usize, knob: usize, value: u8) {
        self.sent[track][knob] = Some(value);
        let Track { channel, knobs, .. } = self.song.tracks[track];
        self.push(Event {
            frame,
            track: track as u8,
            knob: knob as u8,
            bytes: [CONTROL_CHANGE | channel, knobs[knob].controller, value],
        });
    }

    fn end_voices(&mut self, frame: u32, which: impl Fn(&Voice) -> bool) {
        for index in 0..MAX_VOICES {
            if let Some(voice) = self.voices[index].filter(|voice| which(voice)) {
                self.voices[index] = None;
                self.push(Event {
                    frame,
                    track: voice.track,
                    knob: NO_KNOB,
                    bytes: [NOTE_OFF | voice.channel, voice.key, 0],
                });
            }
        }
    }

    fn start_voice(&mut self, frame: u32, track: usize, note: Note) {
        let is_same = |voice: &Voice| usize::from(voice.track) == track && voice.key == note.key;
        self.end_voices(frame, is_same);
        let has_room = self.events.len() < MAX_EVENTS - EVENTS_KEPT_FOR_ENDS;
        if let Some(free) = self
            .voices
            .iter_mut()
            .find(|v| v.is_none())
            .filter(|_| has_room)
        {
            *free = Some(Voice {
                track: track as u8,
                channel: self.song.tracks[track].channel,
                key: note.key,
                ticks_left: note.ticks,
            });
            self.send(
                frame,
                self.target(track),
                NOTE_ON,
                [note.key, note.velocity],
            );
        }
    }

    // ---- MIDI input ----

    fn receive(&mut self, input: MidiInput) {
        let [status, first, second] = input.bytes;
        if status < NOTE_OFF || first > MIDI_MAX || second > MIDI_MAX {
            return;
        }
        match status & STATUS_MASK {
            NOTE_ON if second > 0 => self.key_down(input.frame, first, second),
            NOTE_ON | NOTE_OFF => self.key_up(input.frame, first),
            CONTROL_CHANGE => self.controller(input.frame, first, second),
            0xF0 => {}
            other => self.pass_on(input.frame, other, [first, second]),
        }
    }

    fn key_down(&mut self, frame: u32, key: u8, velocity: u8) {
        self.key_up(frame, key);
        let track = self.track;
        self.end_voices(frame, |voice| {
            usize::from(voice.track) == track && voice.key == key
        });
        let is_first = self.held.iter().all(Option::is_none);
        let place = self.target(track);
        self.held[usize::from(key)] = Some(place);
        self.last_key[track] = key;
        self.send(frame, place, NOTE_ON, [key, velocity]);
        if self.is_live_recording() {
            self.record_key(key, velocity);
        } else if let Some(index) = self.editing {
            let step = &mut self.track_pattern_mut().steps[index];
            if is_first {
                step.clear_notes();
            }
            step.put(Note {
                key,
                velocity,
                nudge: 0,
                ticks: TICKS_PER_STEP as u16,
            });
        }
    }

    fn key_up(&mut self, frame: u32, key: u8) {
        let Some(place) = self.held[usize::from(key)].take() else {
            return;
        };
        self.finish_recorded_key(key);
        self.send(frame, place, NOTE_OFF, [key, 0]);
        let was_last = self.held.iter().all(Option::is_none);
        if was_last && self.recording && !self.playing && self.editing.is_some() {
            self.advance();
        }
    }

    fn controller(&mut self, frame: u32, number: u8, value: u8) {
        if let Some(knob) = self.learning.take() {
            self.command(Command::SetController(knob, number));
        }
        // A file can give one controller to several knobs.
        let knobs = self.song.tracks[self.track].knobs;
        let mut is_knob = false;
        for (index, _) in knobs
            .iter()
            .enumerate()
            .filter(|(_, knob)| knob.controller == number)
        {
            is_knob = true;
            self.turn(index, value, frame);
        }
        if !is_knob {
            self.pass_on(frame, CONTROL_CHANGE, [number, value]);
        }
    }

    fn turn(&mut self, knob: usize, value: u8, frame: u32) {
        self.send_knob(frame, self.track, knob, value);
        let live = self.is_live_recording();
        let own = &mut self.song.tracks[self.track].knobs[knob].value;
        if live || self.editing.is_some() {
            // Only steps change, unless the knob has no value for others to return to.
            own.get_or_insert(value);
        } else {
            *own = Some(value);
        }
        if live {
            self.turns[knob] = Some(Turn {
                value,
                steps_left: STEPS_RECORDED_AFTER_TURN,
            });
            let step = self.current_step[self.track];
            self.track_pattern_mut().steps[step].locks[knob] = Some(value);
        } else if let Some(step) = self.editing {
            self.track_pattern_mut().steps[step].locks[knob] = Some(value);
        }
    }

    // ---- Recording ----

    fn record_key(&mut self, key: u8, velocity: u8) {
        let now = self.tick as f64 - self.wait;
        let near = now.div_euclid(TICKS_PER_STEP as f64) as i64;
        let distance = |step: &i64| (now - self.onset(*step) as f64).abs();
        let step = (near - 1..=near + 1)
            .filter(|step| *step >= 0)
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap_or(0);
        let nudge = if self.song.quantise {
            0
        } else {
            let ticks = (now - self.onset(step) as f64).round();
            ticks.clamp(f64::from(MIN_NUDGE), f64::from(MAX_NUDGE)) as i8
        };
        let track = self.track as u8;
        if self.onset(step) + i64::from(nudge) >= self.tick
            && let Some(free) = self.early.iter_mut().find(|early| early.is_none())
        {
            *free = Some(Early { track, key, step });
        }
        let pattern = self.track_pattern_mut();
        let index = (step % i64::from(pattern.length)) as usize;
        pattern.steps[index].put(Note {
            key,
            velocity,
            nudge,
            ticks: TICKS_PER_STEP as u16,
        });
        self.recorded[usize::from(key)] = Some(Recording {
            track,
            step: index as u8,
            ticks: 0,
        });
    }

    fn finish_recorded_key(&mut self, key: u8) {
        if let Some(recording) = self.recorded[usize::from(key)].take() {
            let track = &mut self.song.patterns[self.pattern].tracks[usize::from(recording.track)];
            let longest = u16::from(track.length) * TICKS_PER_STEP as u16;
            for note in track.steps[usize::from(recording.step)].notes_mut() {
                if note.key == key {
                    note.ticks = recording.ticks.clamp(1, longest);
                }
            }
        }
    }

    fn finish_recorded_keys(&mut self) {
        for key in 0..=MIDI_MAX {
            self.finish_recorded_key(key);
        }
    }

    // ---- Playback ----

    /// Plays `frames` frames and returns the events in them, in order of time,
    /// after those of any commands since the last call. `input` is in order of time.
    pub fn process(&mut self, frames: u32, sample_rate: f64, input: &[MidiInput]) -> &[Event] {
        if self.events_read {
            self.events.clear();
        }
        self.events_read = false;
        let last = frames.saturating_sub(1);
        let mut start = 0;
        for message in input {
            let frame = message.frame.min(last).max(start);
            self.play_frames(start, frame, sample_rate);
            self.receive(MidiInput { frame, ..*message });
            start = frame;
        }
        self.play_frames(start, frames, sample_rate);
        self.events_read = true;
        &self.events
    }

    fn play_frames(&mut self, start: u32, end: u32, sample_rate: f64) {
        if !self.playing || start >= end {
            return;
        }
        let ticks_per_frame = self.song.tempo / 60.0 * TICKS_PER_BEAT as f64 / sample_rate;
        let span = f64::from(end - start) * ticks_per_frame;
        let tolerance = FRAME_TOLERANCE * ticks_per_frame;
        while self.wait < span - tolerance {
            let offset = ((self.wait - tolerance) / ticks_per_frame).ceil();
            let frame = (start + offset.max(0.0) as u32).min(end - 1);
            self.play_tick(frame);
            if !self.playing {
                // The arrangement ended on this tick.
                return;
            }
            self.tick += 1;
            self.wait += 1.0;
        }
        self.wait -= span;
    }

    /// When a step starts, counted like `tick`. Steps count on past the end of the loop.
    fn onset(&self, step: i64) -> i64 {
        let swing = ((self.song.swing - MIN_SWING) * TICKS_PER_SWING_PERCENT).round() as i64;
        step * TICKS_PER_STEP + if step % 2 == 1 { swing } else { 0 }
    }

    fn play_tick(&mut self, frame: u32) {
        let mut length = self.song.patterns[self.pattern].ticks();
        if self.tick > 0 && self.tick % length == 0 {
            let before = self.pattern;
            match self.next() {
                Next::Loop => self.repeats_left = self.repeats_left.saturating_sub(1),
                Next::Chosen(pattern) => {
                    self.queued = None;
                    self.switch_pattern(pattern);
                }
                Next::Section(index) => self.start_section(index),
                Next::End => {
                    self.stop_at(frame);
                    return;
                }
            }
            if self.pattern != before {
                self.tick = 0;
                length = self.song.patterns[self.pattern].ticks();
            }
        }
        for recording in self.recorded.iter_mut().flatten() {
            recording.ticks = recording.ticks.saturating_add(1);
        }
        for voice in self.voices.iter_mut().flatten() {
            voice.ticks_left = voice.ticks_left.saturating_sub(1);
        }
        self.end_voices(frame, |voice| voice.ticks_left == 0);
        if self.click && self.tick % TICKS_PER_BEAT == 0 {
            self.push(Event {
                frame,
                track: CLICK_TRACK,
                knob: NO_KNOB,
                bytes: [u8::from(self.tick % TICKS_PER_BAR == 0), 0, 0],
            });
        }
        // A step can start this much before or after its place on the grid.
        let near = self.tick / TICKS_PER_STEP;
        // The first step of the next loop, which can start early, belongs to
        // another pattern if one is waiting.
        let end = if self.loops_on() {
            i64::MAX
        } else {
            (self.tick / length + 1) * length / TICKS_PER_STEP
        };
        for track in 0..TRACKS {
            for step in ((near - 1).max(0)..=near + 1).filter(|step| *step < end) {
                self.play_step(frame, track, step);
            }
        }
    }

    fn play_step(&mut self, frame: u32, track: usize, step: i64) {
        let onset = self.onset(step);
        let pattern = &self.song.patterns[self.pattern].tracks[track];
        let index = (step % i64::from(pattern.length)) as usize;
        let contents = pattern.steps[index];
        let start_of = |note: &Note| (onset + i64::from(note.nudge)).max(0);
        // Knob values come first, so that a note starts with them.
        let first = contents.notes().iter().map(start_of).fold(onset, i64::min);
        if first == self.tick {
            self.current_step[track] = index;
            self.play_knobs(frame, track, index);
        }
        for note in contents.notes() {
            if start_of(note) != self.tick {
                continue;
            }
            let was_heard = self.early.iter_mut().find(|early| {
                early.is_some_and(|early| {
                    usize::from(early.track) == track && early.key == note.key && early.step == step
                })
            });
            if let Some(early) = was_heard {
                *early = None;
                continue;
            }
            let is_held = self.held[usize::from(note.key)]
                .is_some_and(|place| usize::from(place.track) == track);
            if !is_held && !self.song.tracks[track].muted {
                self.start_voice(frame, track, *note);
            }
        }
    }

    fn play_knobs(&mut self, frame: u32, track: usize, index: usize) {
        for knob in 0..KNOBS {
            if self.is_live_recording()
                && track == self.track
                && let Some(turn) = &mut self.turns[knob]
            {
                let value = turn.value;
                turn.steps_left -= 1;
                if turn.steps_left == 0 {
                    self.turns[knob] = None;
                }
                self.track_pattern_mut().steps[index].locks[knob] = Some(value);
            }
            let stored = self.song.patterns[self.pattern].tracks[track].steps[index].locks[knob];
            if let Some(value) = stored.or(self.song.tracks[track].knobs[knob].value)
                && self.sent[track][knob] != Some(value)
                && !self.song.tracks[track].muted
            {
                self.send_knob(frame, track, knob, value);
            }
        }
    }
}

#[cfg(test)]
#[path = "sequencer_tests.rs"]
mod tests;
