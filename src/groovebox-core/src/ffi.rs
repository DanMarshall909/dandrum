//! The C interface. `src/groovebox/GrooveboxBindings.h` declares the same.
//!
//! Every handle must come from the function here that makes it, must not be used
//! after it is freed, and must not be used by two threads at once except where
//! `clap_host` allows it. Text is UTF-8 and ends in 0; text returned here is freed
//! with `groovebox_text_free`.
#![allow(
    clippy::missing_safety_doc,
    reason = "the same rules hold for every function and are given above"
)]

use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::ptr::null_mut;

use crate::clap_host::{ClapPlugin, Requests, Transport, descriptions};
use crate::pattern::*;
use crate::project::{Chain, Project};
use crate::sequencer::{Command, Event, MidiInput, Sequencer};

/// Stands for "none" in every number of a `View`.
const NONE: i32 = -1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepView {
    pub notes: u8,
    /// The first note's key, velocity and length.
    pub key: u8,
    pub velocity: u8,
    /// One bit for each knob with a stored value.
    pub knobs: u8,
    pub ticks: u16,
}

/// One section of the arrangement. Sections past the last have no plays.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SectionView {
    pub pattern: u8,
    pub repeats: u8,
}

/// Everything the panel shows.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub tempo: f64,
    pub swing: f64,
    pub beats: f64,
    pub is_playing: bool,
    pub is_recording: bool,
    pub quantise: bool,
    pub click: bool,
    pub can_undo: bool,
    pub is_following: bool,
    pub track: i32,
    pub pattern: i32,
    pub queued: i32,
    pub editing: i32,
    pub learning: i32,
    /// The playing section of the arrangement, and how many it has.
    pub section: i32,
    pub section_count: i32,
    /// One bit for each pattern that is not empty.
    pub used_patterns: u32,
    pub playing_step: [i32; TRACKS],
    pub lengths: [i32; TRACKS],
    pub channels: [i32; TRACKS],
    pub muted: [bool; TRACKS],
    pub volumes: [f32; TRACKS],
    /// The selected track's knobs and steps.
    pub controllers: [i32; KNOBS],
    pub knob_values: [i32; KNOBS],
    pub steps: [StepView; MAX_STEPS],
    pub sections: [SectionView; MAX_SECTIONS],
}

fn number(value: Option<usize>) -> i32 {
    value.map_or(NONE, |value| value as i32)
}

fn view(sequencer: &Sequencer) -> View {
    let song = sequencer.song();
    let pattern = &song.patterns[sequencer.pattern()];
    let knobs = &song.tracks[sequencer.track()].knobs;
    let steps = &pattern.tracks[sequencer.track()].steps;
    View {
        tempo: song.tempo,
        swing: song.swing,
        beats: sequencer.beats(),
        is_playing: sequencer.is_playing(),
        is_recording: sequencer.is_recording(),
        quantise: song.quantise,
        click: sequencer.click(),
        can_undo: sequencer.can_undo(),
        is_following: sequencer.is_following(),
        track: sequencer.track() as i32,
        pattern: sequencer.pattern() as i32,
        queued: number(sequencer.queued()),
        editing: number(sequencer.editing()),
        learning: number(sequencer.learning()),
        section: number(sequencer.section()),
        section_count: song.arrangement.len() as i32,
        used_patterns: song
            .patterns
            .iter()
            .enumerate()
            .filter(|(_, pattern)| !pattern.is_empty())
            .fold(0, |bits, (index, _)| bits | 1 << index),
        playing_step: std::array::from_fn(|track| number(sequencer.current_step(track))),
        lengths: std::array::from_fn(|track| pattern.tracks[track].length.into()),
        channels: song.tracks.map(|track| track.channel.into()),
        muted: song.tracks.map(|track| track.muted),
        volumes: song.tracks.map(|track| track.volume),
        controllers: std::array::from_fn(|knob| knobs[knob].controller.into()),
        knob_values: std::array::from_fn(|knob| sequencer.knob_value(knob).map_or(NONE, i32::from)),
        steps: std::array::from_fn(|index| {
            let step = &steps[index];
            let first = step.notes().first().copied().unwrap_or_default();
            let locks = step.locks.iter().enumerate();
            StepView {
                notes: step.notes().len() as u8,
                key: first.key,
                velocity: first.velocity,
                knobs: locks
                    .filter(|(_, lock)| lock.is_some())
                    .fold(0, |bits, (knob, _)| bits | 1 << knob),
                ticks: first.ticks,
            }
        }),
        sections: std::array::from_fn(|index| {
            song.arrangement
                .get(index)
                .map_or(SectionView::default(), |section| SectionView {
                    pattern: section.pattern,
                    repeats: section.repeats,
                })
        }),
    }
}

/// The numbers match `groovebox::Op` in the header.
fn command(op: u32, index: i32, value: f64) -> Option<Command> {
    let at = usize::try_from(index);
    let byte = || value.clamp(0.0, 255.0) as u8;
    let is_on = value != 0.0;
    Some(match op {
        0 => Command::Play,
        1 => Command::Stop,
        2 => Command::ToggleRecord,
        3 => Command::SelectTrack(at.ok()?),
        4 => Command::SelectPattern(at.ok()?),
        5 => Command::ToggleStep(at.ok()?),
        6 => Command::EditStep(at.ok()),
        7 => Command::SetLength(at.ok()?),
        8 => Command::ClearTrack,
        9 => Command::ClearPattern,
        10 => Command::Undo,
        11 => Command::ToggleMute(at.ok()?),
        12 => Command::SetTempo(value),
        13 => Command::SetSwing(value),
        14 => Command::SetQuantise(is_on),
        15 => Command::SetClick(is_on),
        16 => Command::SetChannel(at.ok()?, byte()),
        17 => Command::SetVolume(at.ok()?, value as f32),
        18 => Command::SetController(at.ok()?, byte()),
        19 => Command::LearnController(at.ok()),
        20 => Command::TurnKnob(at.ok()?, byte()),
        21 => Command::ClearKnob(at.ok()?),
        22 => Command::Rest,
        23 => Command::SetStepVelocity(byte()),
        24 => Command::SetStepTicks(value.clamp(1.0, MAX_NOTE_TICKS.into()) as u16),
        25 => Command::FollowArrangement(is_on),
        26 => Command::AddSection,
        27 => Command::ClearArrangement,
        _ => return None,
    })
}

fn to_text(text: &str) -> *mut c_char {
    // Text for C cannot contain 0.
    CString::new(text.replace('\0', "")).map_or(null_mut(), CString::into_raw)
}

/// # Safety
/// `text` must be C text that lives for `'a`, or null.
unsafe fn from_text<'a>(text: *const c_char) -> Result<&'a str, String> {
    if text.is_null() {
        return Err("no text was given".into());
    }
    // SAFETY: as above.
    let text = unsafe { CStr::from_ptr(text) };
    text.to_str().map_err(|error| error.to_string())
}

/// # Safety
/// `target` must be null or have room for a pointer.
unsafe fn put_text(target: *mut *mut c_char, text: &str) {
    if !target.is_null() {
        // SAFETY: as above.
        unsafe { *target = to_text(text) };
    }
}

/// Returns the value, or writes the error and returns null.
///
/// # Safety
/// As `put_text`.
unsafe fn boxed<T>(result: Result<Box<T>, String>, error: *mut *mut c_char) -> *mut T {
    match result {
        Ok(value) => Box::into_raw(value),
        Err(message) => {
            // SAFETY: as above.
            unsafe { put_text(error, &message) };
            null_mut()
        }
    }
}

/// # Safety
/// `data` must hold `count` items, or be null.
unsafe fn items<'a, T>(data: *const T, count: usize) -> &'a [T] {
    if data.is_null() {
        &[]
    } else {
        // SAFETY: as above.
        unsafe { std::slice::from_raw_parts(data, count) }
    }
}

// SAFETY, for every function below: the rules at the top of this file.

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_text_free(text: *mut c_char) {
    if !text.is_null() {
        drop(unsafe { CString::from_raw(text) });
    }
}

// ---- Sequencer ----

#[unsafe(no_mangle)]
pub extern "C" fn groovebox_sequencer_new() -> *mut Sequencer {
    Box::into_raw(Box::new(Sequencer::new(Song::default())))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_sequencer_free(sequencer: *mut Sequencer) {
    if !sequencer.is_null() {
        drop(unsafe { Box::from_raw(sequencer) });
    }
}

/// A stopped sequencer with the same song and place, to save while this one plays on.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_sequencer_copy(sequencer: *const Sequencer) -> *mut Sequencer {
    let sequencer = unsafe { &*sequencer };
    let copy = Sequencer::open(sequencer.song().clone(), sequencer.place());
    Box::into_raw(Box::new(copy))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_sequencer_command(
    sequencer: *mut Sequencer,
    op: u32,
    index: i32,
    value: f64,
) {
    if let Some(command) = command(op, index, value) {
        unsafe { &mut *sequencer }.command(command);
    }
}

/// Points `events` at the events of this block. They last until the next call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_sequencer_process(
    sequencer: *mut Sequencer,
    frames: u32,
    sample_rate: f64,
    input: *const MidiInput,
    input_count: usize,
    events: *mut *const Event,
) -> usize {
    let input = unsafe { items(input, input_count) };
    let result = unsafe { &mut *sequencer }.process(frames, sample_rate, input);
    unsafe { *events = result.as_ptr() };
    result.len()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_sequencer_view(sequencer: *const Sequencer, target: *mut View) {
    unsafe { *target = view(&*sequencer) };
}

/// Writes a project. `chains` is a JSON list with a `Chain` for each track.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_project_save(
    sequencer: *const Sequencer,
    chains: *const c_char,
    error: *mut *mut c_char,
) -> *mut c_char {
    let chains = unsafe { from_text(chains) }.and_then(|chains| {
        serde_json::from_str::<[Chain; TRACKS]>(chains).map_err(|error| error.to_string())
    });
    match chains {
        Ok(chains) => {
            let sequencer = unsafe { &*sequencer };
            let project = Project {
                song: sequencer.song().clone(),
                place: sequencer.place(),
                chains,
            };
            to_text(&project.to_yaml())
        }
        Err(message) => {
            unsafe { put_text(error, &message) };
            null_mut()
        }
    }
}

/// Reads a project and writes its chains in the form that `groovebox_project_save` takes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_project_open(
    yaml: *const c_char,
    chains: *mut *mut c_char,
    error: *mut *mut c_char,
) -> *mut Sequencer {
    let opened = unsafe { from_text(yaml) }
        .and_then(Project::from_yaml)
        .map(|project| {
            let json = serde_json::to_string(&project.chains).unwrap_or_default();
            unsafe { put_text(chains, &json) };
            Box::new(Sequencer::open(project.song, project.place))
        });
    unsafe { boxed(opened, error) }
}

// ---- CLAP ----

/// Lists the plugins in a file as JSON.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_describe(
    path: *const c_char,
    error: *mut *mut c_char,
) -> *mut c_char {
    let found = unsafe { from_text(path) }.and_then(|path| descriptions(Path::new(path)));
    match found {
        Ok(found) => to_text(&serde_json::to_string(&found).unwrap_or_default()),
        Err(message) => {
            unsafe { put_text(error, &message) };
            null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_open(
    path: *const c_char,
    id: *const c_char,
    error: *mut *mut c_char,
) -> *mut ClapPlugin {
    let opened = unsafe { from_text(path) }
        .and_then(|path| ClapPlugin::open(Path::new(path), unsafe { from_text(id) }?));
    unsafe { boxed(opened, error) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_free(plugin: *mut ClapPlugin) {
    if !plugin.is_null() {
        drop(unsafe { Box::from_raw(plugin) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_channels(
    plugin: *const ClapPlugin,
    inputs: *mut u32,
    outputs: *mut u32,
) {
    unsafe { (*inputs, *outputs) = (*plugin).main_channels() };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_activate(
    plugin: *const ClapPlugin,
    sample_rate: f64,
    max_frames: u32,
) -> bool {
    unsafe { &*plugin }
        .activate(sample_rate, max_frames)
        .is_ok()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_deactivate(plugin: *const ClapPlugin) {
    unsafe { &*plugin }.deactivate();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_latency(plugin: *const ClapPlugin) -> u32 {
    unsafe { &*plugin }.latency()
}

/// Processes two channels in place.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_process(
    plugin: *const ClapPlugin,
    left: *mut f32,
    right: *mut f32,
    frames: u32,
    midi: *const MidiInput,
    midi_count: usize,
    transport: Transport,
) {
    let frames = frames as usize;
    let (left, right) = unsafe {
        (
            std::slice::from_raw_parts_mut(left, frames),
            std::slice::from_raw_parts_mut(right, frames),
        )
    };
    let midi = unsafe { items(midi, midi_count) };
    unsafe { &*plugin }.process(&mut [left, right], midi, transport);
}

/// The parameters as JSON, in the order of their indexes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_parameters(plugin: *const ClapPlugin) -> *mut c_char {
    let parameters = unsafe { &*plugin }.parameters();
    to_text(&serde_json::to_string(parameters).unwrap_or_default())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_value(plugin: *const ClapPlugin, index: u32) -> f64 {
    unsafe { &*plugin }.value(index as usize)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_set_value(
    plugin: *const ClapPlugin,
    index: u32,
    value: f64,
) {
    unsafe { &*plugin }.set_value(index as usize, value);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_value_text(
    plugin: *const ClapPlugin,
    index: u32,
    value: f64,
) -> *mut c_char {
    to_text(&unsafe { &*plugin }.value_text(index as usize, value))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_pump(plugin: *const ClapPlugin) -> Requests {
    unsafe { &*plugin }.pump()
}

/// Passes on values that wait for the next block. Keep `groovebox_clap_process` away.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_pass_on_values(plugin: *const ClapPlugin) {
    unsafe { &*plugin }.pass_on_values();
}

/// Gives the state to `write`, and returns false if the plugin fails.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_save_state(
    plugin: *const ClapPlugin,
    context: *mut std::ffi::c_void,
    write: extern "C" fn(*mut std::ffi::c_void, *const u8, usize),
) -> bool {
    let state = unsafe { &*plugin }.save_state();
    if let Some(state) = &state {
        write(context, state.as_ptr(), state.len());
    }
    state.is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_load_state(
    plugin: *const ClapPlugin,
    data: *const u8,
    size: usize,
) -> bool {
    unsafe { &*plugin }.load_state(unsafe { items(data, size) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_has_editor(plugin: *const ClapPlugin) -> bool {
    unsafe { &*plugin }.has_editor()
}

/// Opens the editor in a native window and writes its size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_open_editor(
    plugin: *const ClapPlugin,
    parent: usize,
    width: *mut u32,
    height: *mut u32,
) -> bool {
    let size = unsafe { &*plugin }.open_editor(parent);
    if let Some(size) = size {
        unsafe { (*width, *height) = size };
    }
    size.is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_can_resize_editor(plugin: *const ClapPlugin) -> bool {
    unsafe { &*plugin }.can_resize_editor()
}

/// Resizes the editor, and writes the size it took.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_resize_editor(
    plugin: *const ClapPlugin,
    width: *mut u32,
    height: *mut u32,
) -> bool {
    let size = unsafe { &*plugin }.resize_editor(unsafe { *width }, unsafe { *height });
    if let Some(size) = size {
        unsafe { (*width, *height) = size };
    }
    size.is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn groovebox_clap_close_editor(plugin: *const ClapPlugin) {
    unsafe { &*plugin }.close_editor();
}

#[cfg(test)]
#[path = "ffi_tests.rs"]
mod tests;
