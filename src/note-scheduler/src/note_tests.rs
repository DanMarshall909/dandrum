use crate::test_rig::*;
use crate::*;

#[test]
fn a_note_starts_and_ends_on_its_frames_at_every_block_size() {
    for block in BLOCK_SIZES {
        let mut rig = Rig::playing();
        rig.schedule(&[note(3, 1.0, 60, 0.5)]);
        rig.run(48_000, block);
        let output = |kind, frame: u64, value| {
            let output = Output {
                frame: (frame % block as u64) as u32,
                kind,
                track: 3,
                number: 60,
                value,
                ramp_frames: 0,
            };
            (frame, output)
        };
        assert_eq!(
            rig.heard,
            [
                output(OutputKind::NoteStart, 24_000, 0.5),
                output(OutputKind::NoteEnd, 36_000, 0.0),
            ],
            "in blocks of {block}"
        );
    }
}

#[test]
fn a_beat_between_two_frames_falls_on_the_later_one() {
    for block in BLOCK_SIZES {
        let mut rig = Rig::new(44_100.0, 130.0);
        rig.schedule(&[note(1, 1.0, 60, 1.0)]);
        rig.control.play();
        rig.run(60_000, block);
        assert_eq!(rig.starts(), [(20_354, 1, 60)], "in blocks of {block}");
        assert_eq!(rig.ends(), [(40_708, 1, 60)], "in blocks of {block}");
    }
}

/// 0.1 + 0.2 is a little more than 0.3 in a computer, which must not cost a frame.
#[test]
fn a_beat_that_was_added_up_keeps_its_frame() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 0.1 + 0.2, 60, 0.1 + 0.2)]);
    rig.run(24_000, 512);
    assert_eq!(rig.starts(), [(7_200, 1, 60)]);
    assert_eq!(rig.ends(), [(14_400, 1, 60)]);
}

#[test]
fn notes_play_in_the_order_of_their_beats() {
    let mut rig = Rig::playing();
    for (beat, number) in [(3.0, 63), (1.0, 61), (2.0, 62)] {
        rig.schedule(&[note(1, beat, number, 0.5)]);
    }
    rig.run(4 * BEAT as usize, 512);
    assert_eq!(
        rig.starts(),
        [(BEAT, 1, 61), (2 * BEAT, 1, 62), (3 * BEAT, 1, 63)]
    );
}

#[test]
fn notes_of_one_beat_play_in_the_order_they_were_given() {
    let mut rig = Rig::playing();
    let chord: Vec<_> = (40..90).map(|number| note(1, 1.0, number, 0.5)).collect();
    rig.schedule(&chord);
    rig.run(2 * BEAT as usize, 512);
    let numbers: Vec<_> = rig.starts().iter().map(|(_, _, number)| *number).collect();
    assert_eq!(numbers, (40..90).collect::<Vec<_>>());
}

#[test]
fn a_pitch_that_still_sounds_is_ended_before_it_starts_again() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 0.0, 60, 2.0), note(1, 1.0, 60, 2.0)]);
    rig.run(4 * BEAT as usize, 512);
    let heard: Vec<_> = rig
        .heard
        .iter()
        .map(|(frame, output)| (*frame, output.kind))
        .collect();
    assert_eq!(
        heard,
        [
            (0, OutputKind::NoteStart),
            (BEAT, OutputKind::NoteEnd),
            (BEAT, OutputKind::NoteStart),
            (3 * BEAT, OutputKind::NoteEnd),
        ],
        "the first one's own end does not cut the second"
    );
}

#[test]
fn a_note_that_ends_as_the_same_pitch_starts_ends_first() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 1.0, 60, 1.0), note(1, 0.0, 60, 1.0)]);
    rig.run(BEAT as usize + 1, 512);
    let kinds: Vec<_> = rig.heard.iter().map(|(_, output)| output.kind).collect();
    use OutputKind::*;
    assert_eq!(kinds, [NoteStart, NoteEnd, NoteStart]);
}

#[test]
fn each_track_starts_only_its_own_note() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 1.0, 60, 2.0), note(2, 2.0, 60, 2.0)]);
    rig.run(5 * BEAT as usize, 512);
    assert_eq!(rig.starts(), [(BEAT, 1, 60), (2 * BEAT, 2, 60)]);
    assert_eq!(
        rig.ends(),
        [(3 * BEAT, 1, 60), (4 * BEAT, 2, 60)],
        "the same pitch on another track ends nothing"
    );
}

#[test]
fn a_tempo_change_moves_what_waits_and_what_sounds() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 0.0, 60, 2.0), note(1, 1.5, 62, 1.0)]);
    rig.run(BEAT as usize, 512);
    rig.control.set_tempo(60.0);
    rig.run(4 * BEAT as usize, 512);
    assert_eq!(rig.starts(), [(0, 1, 60), (2 * BEAT, 1, 62)]);
    assert_eq!(rig.ends(), [(3 * BEAT, 1, 60), (4 * BEAT, 1, 62)]);
}

#[test]
fn even_the_shortest_note_sounds_for_a_frame() {
    for block in BLOCK_SIZES {
        let mut rig = Rig::playing();
        rig.schedule(&[note(1, 1.0, 60, 1.0e-9)]);
        rig.run(2 * BEAT as usize, block);
        assert_eq!(rig.starts(), [(BEAT, 1, 60)]);
        assert_eq!(rig.ends(), [(BEAT + 1, 1, 60)], "in blocks of {block}");
    }
}

#[test]
fn play_again_ends_what_sounds_and_keeps_what_waits() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 0.0, 60, 4.0), note(1, 2.0, 62, 1.0)]);
    rig.run(BEAT as usize, 512);
    rig.control.play();
    rig.run(4 * BEAT as usize, 512);
    assert_eq!(rig.ends(), [(BEAT, 1, 60), (4 * BEAT, 1, 62)]);
    assert_eq!(rig.starts(), [(0, 1, 60), (3 * BEAT, 1, 62)]);
}

#[test]
fn a_note_that_makes_no_sense_is_refused() {
    let mut rig = Rig::playing();
    let loud = |velocity| Event {
        action: Action::Note {
            note: 60,
            velocity,
            length: 1.0,
        },
        ..note(1, 1.0, 60, 1.0)
    };
    for event in [
        note(1, -0.5, 60, 1.0),
        note(1, f64::NAN, 60, 1.0),
        note(1, f64::INFINITY, 60, 1.0),
        note(1, 1.0, 128, 1.0),
        note(1, 1.0, 60, 0.0),
        note(1, 1.0, 60, f64::NAN),
        note(1, 1.0, 60, f64::INFINITY),
        note(ALL_TRACKS, 1.0, 60, 1.0),
        loud(0.0),
        loud(1.1),
        loud(f32::NAN),
    ] {
        assert_eq!(rig.control.schedule(&[event]), 0, "{event:?}");
    }
    rig.schedule(&[note(1, 0.0, 127, 1.0), loud(1.0)]);
    rig.run(4 * BEAT as usize, 512);
    assert_eq!(rig.starts().len(), 2, "only the two that make sense play");
}
