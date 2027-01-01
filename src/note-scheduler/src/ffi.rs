//! The C interface. `NoteSchedulerBindings.h` declares the same.
//!
//! A handle must come from `note_scheduler_create`. `note_scheduler_destroy` may be
//! called only once no other call is running or will follow. `note_scheduler_render`
//! and `note_scheduler_clock` belong to the audio thread. Every other function may be called while it runs, from
//! one thread at a time.
#![allow(
    clippy::missing_safety_doc,
    reason = "the same rules hold for every function and are given above"
)]

use crate::control::is_rate;
use crate::{Action, Clock, Control, Event, Output, Player, Status, scheduler};

/// The halves are reached apart and never through a reference to the whole, as two
/// threads use them at once.
pub struct NoteScheduler {
    control: Control,
    player: Player,
}

const NOTE: u32 = 0;
pub(crate) const CHANGE: u32 = 1;

/// An `Event` as C has it. A `kind` of `NOTE` or `CHANGE` says what the rest means.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CEvent {
    pub kind: u32,
    pub track: u32,
    pub beat: f64,
    /// In beats; 0 for a change that is no ramp.
    pub length: f64,
    /// The note or the control.
    pub number: u32,
    /// The velocity, or the value the control moves to.
    pub value: f32,
}

/// Nothing if the kind or the note is none there is.
fn event(event: &CEvent) -> Option<Event> {
    let CEvent { length, value, .. } = *event;
    let action = match event.kind {
        NOTE => Action::Note {
            note: event.number.try_into().ok()?,
            velocity: value,
            length,
        },
        CHANGE => Action::Change {
            control: event.number,
            value,
            length,
        },
        _ => return None,
    };
    Some(Event {
        track: event.track,
        beat: event.beat,
        action,
    })
}

/// Null if the rate is not a positive number of frames per second.
#[unsafe(no_mangle)]
pub extern "C" fn note_scheduler_create(sample_rate: f64) -> *mut NoteScheduler {
    scheduler(sample_rate).map_or(std::ptr::null_mut(), |(control, player)| {
        Box::into_raw(Box::new(NoteScheduler { control, player }))
    })
}

/// False, and nothing is changed, if the rate is not a positive number of frames per second.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_set_sample_rate(
    handle: *mut NoteScheduler,
    sample_rate: f64,
) -> bool {
    let is_usable = is_rate(sample_rate);
    if is_usable {
        unsafe { &mut (*handle).player }.set_sample_rate(sample_rate);
    }
    is_usable
}

/// Null is allowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_destroy(handle: *mut NoteScheduler) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_play(handle: *mut NoteScheduler) -> bool {
    unsafe { &mut (*handle).control }.play()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_stop(handle: *mut NoteScheduler) -> bool {
    unsafe { &mut (*handle).control }.stop()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_set_tempo(
    handle: *mut NoteScheduler,
    beats_per_minute: f64,
) -> bool {
    unsafe { &mut (*handle).control }.set_tempo(beats_per_minute)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_repeat_ramps(handle: *mut NoteScheduler) {
    unsafe { &mut (*handle).player }.repeat_ramps()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_take_over(
    handle: *mut NoteScheduler,
    track: u32,
    control: u32,
    frame: u32,
) {
    unsafe { &mut (*handle).player }.take_over(track, control, frame)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_clear(
    handle: *mut NoteScheduler,
    track: u32,
    from_beat: f64,
) -> bool {
    unsafe { &mut (*handle).control }.clear(track, from_beat)
}

/// `events` may be null if `count` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_schedule(
    handle: *mut NoteScheduler,
    events: *const CEvent,
    count: usize,
) -> usize {
    if count == 0 {
        return 0;
    }
    let events = unsafe { std::slice::from_raw_parts(events, count) };
    unsafe { &mut (*handle).control }.schedule_all(events.iter().map(event))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_status(handle: *const NoteScheduler) -> Status {
    unsafe { &(*handle).control }.status()
}

/// Fills in `frames` levels and answers `output_count` outputs, which stay where they
/// are until the next call. `levels` may be null if `frames` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_render(
    handle: *mut NoteScheduler,
    levels: *mut f32,
    frames: u32,
    output_count: *mut usize,
) -> *const Output {
    let levels = if frames == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(levels, frames as usize) }
    };
    let outputs = unsafe { &mut (*handle).player }.render(levels);
    unsafe { *output_count = outputs.len() };
    outputs.as_ptr()
}

/// Where the block that was rendered last lies in the music.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn note_scheduler_clock(handle: *const NoteScheduler) -> Clock {
    unsafe { &(*handle).player }.clock()
}
