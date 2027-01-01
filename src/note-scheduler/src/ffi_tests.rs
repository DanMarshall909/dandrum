use std::ptr::{null, null_mut};

use crate::ffi::*;
use crate::*;

const NOTE: CEvent = CEvent {
    kind: 0,
    track: 1,
    beat: 1.0,
    length: 0.5,
    number: 60,
    value: 0.5,
};

/// Renders one block of `frames` and answers its outputs and levels.
fn render(handle: *mut NoteScheduler, frames: usize) -> (Vec<Output>, Vec<f32>) {
    let mut levels = vec![-1.0; frames];
    let mut count = usize::MAX;
    let outputs = unsafe {
        let outputs = note_scheduler_render(handle, levels.as_mut_ptr(), frames as u32, &mut count);
        std::slice::from_raw_parts(outputs, count)
    };
    (outputs.to_vec(), levels)
}

#[test]
fn c_plays_notes_and_changes_and_stops() {
    let handle = note_scheduler_create(48_000.0);
    let change = CEvent {
        kind: 1,
        number: 300,
        value: -2.0,
        ..NOTE
    };
    unsafe {
        assert!(note_scheduler_set_tempo(handle, 60.0));
        assert!(!note_scheduler_set_tempo(handle, 0.0));
        assert_eq!(
            note_scheduler_schedule(handle, [NOTE, change].as_ptr(), 2),
            2
        );
        assert!(note_scheduler_play(handle));
        let (outputs, levels) = render(handle, 60_000);
        let output = |kind, number, value, ramp_frames| Output {
            frame: 48_000,
            kind,
            track: 1,
            number,
            value,
            ramp_frames,
        };
        assert_eq!(
            outputs,
            [
                output(OutputKind::Change, 300, -2.0, 24_000),
                output(OutputKind::NoteStart, 60, 0.5, 0)
            ]
        );
        assert!(levels.iter().all(|level| *level == 1.0));
        let clock = note_scheduler_clock(handle);
        assert_eq!((clock.beat, clock.beats_per_frame), (0.0, 1.0 / 48_000.0));
        let status = note_scheduler_status(handle);
        assert_eq!((status.position, status.is_playing), (1.25, true));

        let later = CEvent { beat: 1.5, ..NOTE };
        assert_eq!(note_scheduler_schedule(handle, &later, 1), 1);
        assert!(note_scheduler_clear(handle, 1, 1.5));
        assert!(note_scheduler_stop(handle));
        let (outputs, levels) = render(handle, 30_000);
        let kinds: Vec<_> = outputs.iter().map(|output| output.kind).collect();
        assert_eq!(
            kinds,
            [
                OutputKind::RampEnd,
                OutputKind::NoteEnd,
                OutputKind::FadeOver
            ]
        );
        assert_eq!((levels[12_000], levels[24_000]), (0.5, 0.0));
        note_scheduler_destroy(handle);
    }
}

#[test]
fn c_is_told_of_events_that_make_no_sense() {
    let handle = note_scheduler_create(48_000.0);
    unsafe {
        // 316 would be note 60 if it were cut to a byte.
        for event in [
            CEvent { kind: 2, ..NOTE },
            CEvent {
                number: 316,
                ..NOTE
            },
        ] {
            assert_eq!(
                note_scheduler_schedule(handle, [NOTE, event].as_ptr(), 2),
                1
            );
        }
        assert_eq!(note_scheduler_status(handle).refused, 2);
        note_scheduler_destroy(handle);
    }
}

#[test]
fn c_may_pass_nothing() {
    assert!(note_scheduler_create(0.0).is_null());
    unsafe {
        note_scheduler_destroy(null_mut());
        let handle = note_scheduler_create(48_000.0);
        assert_eq!(note_scheduler_schedule(handle, null(), 0), 0);
        let mut count = 1;
        note_scheduler_render(handle, null_mut(), 0, &mut count);
        assert_eq!(count, 0);
        note_scheduler_destroy(handle);
    }
}

#[test]
fn c_changes_the_sample_rate() {
    let handle = note_scheduler_create(48_000.0);
    unsafe {
        assert!(note_scheduler_set_sample_rate(handle, 44_100.0));
        assert!(!note_scheduler_set_sample_rate(handle, 0.0));
        let mut levels = [0.0; 1];
        let mut count = 0;
        note_scheduler_play(handle);
        note_scheduler_render(handle, levels.as_mut_ptr(), 1, &mut count);
        assert_eq!(note_scheduler_clock(handle).beats_per_frame, 2.0 / 44_100.0);
        note_scheduler_destroy(handle);
    }
}

#[test]
fn c_sees_to_ramps() {
    let handle = note_scheduler_create(48_000.0);
    let ramp = CEvent {
        kind: CHANGE,
        track: 0,
        beat: 0.0,
        length: 4.0,
        number: 5,
        value: 1.0,
    };
    let mut levels = [0.0; 64];
    let mut given = |handle| {
        let mut count = 0;
        unsafe { note_scheduler_render(handle, levels.as_mut_ptr(), 64, &mut count) };
        count
    };
    unsafe {
        assert_eq!(note_scheduler_schedule(handle, &ramp, 1), 1);
        note_scheduler_play(handle);
        assert_eq!(given(handle), 1);
        note_scheduler_repeat_ramps(handle);
        assert_eq!((given(handle), given(handle)), (1, 0), "once more");
        note_scheduler_take_over(handle, 0, 5, u32::MAX);
        note_scheduler_repeat_ramps(handle);
        assert_eq!(given(handle), 0, "it is no longer the scheduler's");
        note_scheduler_destroy(handle);
    }
}
