use std::time::{Duration, Instant};

use crate::test_rig::*;
use crate::*;

#[test]
fn a_late_note_starts_at_once_and_keeps_its_length() {
    let mut rig = Rig::playing();
    rig.run(2 * BEAT as usize, 512);
    rig.schedule(&[note(1, 1.0, 60, 1.0)]);
    rig.run(2 * BEAT as usize, 512);
    assert_eq!(rig.starts(), [(2 * BEAT, 1, 60)]);
    assert_eq!(rig.ends(), [(3 * BEAT, 1, 60)]);
    assert_eq!(rig.control.status().late_notes, 1);
}

#[test]
fn late_events_are_counted_by_kind() {
    let mut rig = Rig::playing();
    rig.run(2 * BEAT as usize, 512);
    rig.schedule(&[
        note(1, 1.0, 60, 1.0),
        change(1, 1.0, 7, 1.0, 0.0),
        change(1, 1.1, 7, 1.0, 0.0),
        change(1, 1.0, 8, 1.0, 1.0),
        change(1, 1.1, 8, 1.0, 1.0),
        change(1, 1.2, 8, 0.5, 1.0),
    ]);
    rig.run(512, 512);
    let status = rig.control.status();
    let late = (status.late_notes, status.late_changes, status.late_ramps);
    assert_eq!(late, (1, 2, 3));
    assert_eq!(
        rig.heard.last().unwrap().1.kind,
        OutputKind::NoteStart,
        "late or not, changes come before notes"
    );
    let ramp = rig.heard[rig.heard.len() - 2].1;
    assert_eq!(
        (ramp.value, ramp.ramp_frames),
        (0.5, BEAT as u32),
        "a late ramp keeps its length too"
    );
}

#[test]
fn an_event_is_late_once_its_frame_has_been_rendered() {
    let late = |beat| {
        let mut rig = Rig::playing();
        rig.run(BEAT as usize, 512);
        rig.schedule(&[note(1, beat, 60, 1.0)]);
        rig.run(512, 512);
        assert_eq!(rig.starts(), [(BEAT, 1, 60)]);
        rig.control.status().late_notes
    };
    let frame = 1.0 / BEAT as f64;
    assert_eq!(late(1.0), 0, "the next frame");
    assert_eq!(late(1.0 - 0.5 * frame), 0, "between the last and the next");
    assert_eq!(late(1.0 - frame), 1, "the last frame");
}

#[test]
fn a_tempo_change_makes_nothing_late() {
    let mut rig = Rig::new(RATE, 300.0);
    rig.control.play();
    rig.run(BEAT as usize, 512);
    let between = rig.position() - 0.5 * 300.0 / (60.0 * RATE);
    rig.schedule(&[note(1, between, 60, 1.0)]);
    rig.control.set_tempo(20.0);
    rig.schedule(&[note(1, between, 62, 1.0)]);
    rig.run(512, 512);
    assert_eq!(rig.starts().len(), 2);
    assert_eq!(rig.control.status().late_notes, 0);
}

#[test]
fn nothing_is_late_for_a_new_play() {
    let mut rig = Rig::playing();
    rig.run(BEAT as usize, 512);
    rig.control.play();
    rig.schedule(&[note(1, 0.0, 60, 1.0)]);
    rig.run(512, 512);
    assert_eq!(rig.starts(), [(BEAT, 1, 60)]);
    assert_eq!(rig.control.status().late_notes, 0);
}

#[test]
fn an_event_is_not_late_for_the_play_that_follows_it_in_one_block() {
    let mut rig = Rig::playing();
    rig.run(2 * BEAT as usize, 512);
    rig.schedule(&[note(1, 1.0, 60, 1.0)]);
    rig.control.play();
    rig.run(3 * BEAT as usize, 512);
    assert_eq!(rig.starts(), [(3 * BEAT, 1, 60)]);
    assert_eq!(rig.ends(), [(4 * BEAT, 1, 60)]);
    assert_eq!(rig.control.status().late_notes, 0);
}

#[test]
fn an_event_that_finds_the_queue_full_takes_no_room() {
    let mut rig = Rig::new(RATE, 120.0);
    let calls = 0..2 * CAPACITY;
    let taken = calls.take_while(|_| rig.control.clear(ALL_TRACKS, 0.0));
    assert!(taken.count() < 2 * CAPACITY, "the queue has an end");
    assert_eq!(rig.control.schedule(&[note(1, 0.0, 60, 1.0)]), 0);
    rig.run(512, 512);
    let events = vec![note(1, 0.0, 60, 1.0); CAPACITY];
    assert_eq!(rig.control.schedule(&events), CAPACITY);
}

#[test]
fn a_full_list_takes_what_fits_and_says_how_many() {
    let mut rig = Rig::new(RATE, 120.0);
    let events: Vec<_> = (0..CAPACITY + 10)
        .map(|index| note(index as u32, 1.0, 60, 0.5))
        .collect();
    assert_eq!(rig.control.schedule(&events[..10]), 10);
    assert_eq!(rig.control.schedule(&events[10..]), CAPACITY - 10);
    assert_eq!(rig.control.status().refused, 10);
    rig.control.play();
    rig.run(2 * BEAT as usize, 512);
    let tracks: Vec<_> = rig.starts().iter().map(|(_, track, _)| *track).collect();
    assert_eq!(tracks, (0..CAPACITY as u32).collect::<Vec<_>>());
    assert_eq!(
        rig.control.schedule(&events),
        CAPACITY,
        "there is room again once they are over"
    );
}

#[test]
fn room_comes_back_however_an_event_ends() {
    let full = |event: Event| vec![event; CAPACITY];
    let ends: [fn(&mut Rig); 5] = [
        |rig| assert!(rig.control.clear(ALL_TRACKS, 0.0)),
        |rig| assert!(rig.control.stop()),
        |rig| {
            rig.run(2 * BEAT as usize, 512);
            assert!(rig.control.play());
        },
        |rig| {
            rig.run(2 * BEAT as usize, 512);
            assert!(rig.control.stop());
            rig.run(BEAT as usize, 512);
        },
        |rig| rig.run(6 * BEAT as usize, 512),
    ];
    let events = [
        note(1, 1.0, 60, 4.0),
        change(1, 1.0, 7, 1.0, 0.0),
        change(1, 1.0, 7, 1.0, 4.0),
    ];
    for event in events {
        for (index, end) in ends.iter().enumerate() {
            let mut rig = Rig::playing();
            rig.schedule(&full(event));
            end(&mut rig);
            rig.run(512, 512);
            let taken = rig.control.schedule(&full(event));
            assert_eq!(taken, CAPACITY, "way {index} for {event:?}");
            assert_eq!(
                rig.control.schedule(&[event]),
                0,
                "and no more room than that"
            );
        }
    }
}

#[test]
fn what_sounds_takes_room() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 0.0, 60, 2.0), change(1, 0.0, 7, 1.0, 2.0)]);
    rig.run(BEAT as usize, 512);
    let more = vec![note(2, 3.0, 60, 1.0); CAPACITY];
    assert_eq!(rig.control.schedule(&more), CAPACITY - 2);
}

#[test]
fn only_what_is_over_gives_room_back() {
    let full = vec![note(9, 9.0, 60, 1.0); CAPACITY];
    let mut rig = Rig::playing();
    rig.schedule(&[1.0, 2.0, 3.0].map(|beat| note(1, beat, 60, 1.0)));
    rig.control.clear(1, 3.0);
    rig.run(512, 512);
    assert_eq!(rig.control.schedule(&full), CAPACITY - 2, "two still wait");

    let mut rig = Rig::playing();
    rig.schedule(&[1, 2, 3].map(|control| change(1, 0.0, control, 1.0, 4.0)));
    rig.schedule(&[change(1, 1.0, 3, 0.0, 0.0)]);
    rig.run(2 * BEAT as usize, 512);
    assert_eq!(rig.control.schedule(&full), CAPACITY - 2, "two still move");
}

#[test]
fn events_after_one_that_is_refused_are_refused_too() {
    let mut rig = Rig::playing();
    let events = [
        note(1, 0.0, 60, 1.0),
        note(1, -1.0, 61, 1.0),
        note(1, 0.0, 62, 1.0),
    ];
    assert_eq!(rig.control.schedule(&events), 1);
    assert_eq!(rig.control.status().refused, 2);
    rig.run(512, 512);
    assert_eq!(rig.starts(), [(0, 1, 60)]);
}

#[test]
fn a_full_list_still_lets_commands_through() {
    let mut rig = Rig::playing();
    rig.schedule(&vec![note(1, 1.0, 60, 1.0); CAPACITY]);
    assert!(rig.control.stop());
    let taken = (0..CAPACITY).take_while(|_| rig.control.play()).count();
    assert!(
        (100..CAPACITY).contains(&taken),
        "calls are refused, and not lost, when no block takes them: {taken}"
    );
    rig.run(512, 512);
    assert!(rig.control.play(), "and taken again after a block");
}

#[test]
fn a_note_scheduled_before_play_starts_with_it() {
    let mut rig = Rig::new(RATE, 120.0);
    rig.schedule(&[note(1, 0.0, 60, 1.0)]);
    rig.run(1_000, 512);
    assert!(rig.heard.is_empty(), "nothing plays while stopped");
    rig.control.play();
    rig.run(1_000, 512);
    assert_eq!(rig.starts(), [(1_000, 1, 60)], "the first frame of playing");
    assert_eq!(rig.control.status().late_notes, 0);
}

#[test]
fn playing_does_not_allocate() {
    let mut rig = Rig::new(RATE, 120.0);
    let mut levels = [0.0; 4096];
    let render = |rig: &mut Rig, levels: &mut [f32]| {
        let mut outputs = 0;
        let count = allocation_counter::measure(|| outputs = rig.player.render(levels).len());
        assert_eq!((count.count_total, count.bytes_total), (0, 0));
        outputs
    };
    // As much as can happen: every event starts and ends within one block.
    let notes: Vec<_> = (0..CAPACITY as u32)
        .map(|track| note(track, 0.01, 60, 0.01))
        .collect();
    rig.schedule(&notes);
    rig.control.play();
    assert_eq!(render(&mut rig, &mut levels), 2 * CAPACITY);

    let half = CAPACITY as u32 / 2;
    let held: Vec<_> = (0..half)
        .flat_map(|track| [note(track, 0.2, 60, 9.0), change(track, 0.2, 7, 1.0, 9.0)])
        .collect();
    rig.schedule(&held);
    assert_eq!(render(&mut rig, &mut levels), CAPACITY);
    rig.control.set_tempo(60.0);
    rig.control.clear(ALL_TRACKS, 0.0);
    assert_eq!(render(&mut rig, &mut levels), half as usize, "the ramps");
    rig.control.stop();
    assert_eq!(
        render(&mut rig, &mut levels),
        half as usize,
        "the ramps end"
    );
    rig.control.play();
    assert_eq!(
        render(&mut rig, &mut levels),
        half as usize,
        "the notes end"
    );
}

/// A lock would have to be one of these types, so this covers every path.
#[test]
fn playing_holds_no_lock() {
    for (file, source) in [
        ("control.rs", include_str!("control.rs")),
        ("player.rs", include_str!("player.rs")),
        ("transport.rs", include_str!("transport.rs")),
        ("waiting.rs", include_str!("waiting.rs")),
    ] {
        for lock in ["Mutex", "RwLock", "Condvar", "Barrier", "mpsc", "OnceLock"] {
            assert!(!source.contains(lock), "{file} uses {lock}");
        }
    }
}

#[test]
fn events_cross_from_another_thread_once_and_in_order() {
    const NOTES: u32 = 20_000;
    let Rig {
        mut control,
        mut player,
        ..
    } = Rig::playing();
    let deadline = Instant::now() + Duration::from_secs(10);
    let sender = std::thread::spawn(move || {
        for track in 0..NOTES {
            let event = [note(track, f64::from(track) * 0.00001, 60, 0.001)];
            while control.schedule(&event) == 0 {
                assert!(Instant::now() < deadline, "room comes back");
                std::thread::yield_now();
            }
        }
    });
    let mut started = Vec::new();
    let mut blocks_after_last = 0;
    while blocks_after_last < 1_000 {
        // Asked first: what was sent before it finished is in the blocks that follow.
        blocks_after_last += u32::from(sender.is_finished());
        let mut levels = [0.0; 64];
        let outputs = player.render(&mut levels).iter();
        let starts = outputs.filter(|output| output.kind == OutputKind::NoteStart);
        started.extend(starts.map(|output| output.track));
    }
    sender.join().unwrap();
    assert_eq!(started, (0..NOTES).collect::<Vec<_>>());
}
