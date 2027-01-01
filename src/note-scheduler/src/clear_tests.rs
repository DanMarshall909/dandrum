use crate::test_rig::*;
use crate::*;

#[test]
fn a_bar_is_rewritten_from_a_beat() {
    let mut rig = Rig::playing();
    rig.schedule(&[4.0, 5.0, 6.0].map(|beat| note(1, beat, 60, 0.25)));
    rig.run(BEAT as usize, 512);
    assert!(rig.control.clear(1, 5.0));
    rig.schedule(&[note(1, 5.5, 62, 0.25)]);
    rig.run(7 * BEAT as usize, 512);
    assert_eq!(
        rig.starts(),
        [(4 * BEAT, 1, 60), (5 * BEAT + BEAT / 2, 1, 62)]
    );
}

#[test]
fn a_note_that_has_started_keeps_its_length() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 4.0, 60, 2.0)]);
    rig.run(4 * BEAT as usize + 512, 512);
    rig.control.clear(1, 5.0);
    rig.run(4 * BEAT as usize, 512);
    assert_eq!(rig.ends(), [(6 * BEAT, 1, 60)]);
}

#[test]
fn clearing_one_track_leaves_the_others() {
    let mut rig = Rig::playing();
    rig.schedule(&[
        note(1, 1.0, 60, 0.5),
        change(1, 1.0, 7, 1.0, 0.0),
        note(2, 1.0, 62, 0.5),
        change(2, 1.0, 7, 1.0, 0.0),
    ]);
    rig.control.clear(1, 0.0);
    rig.run(2 * BEAT as usize, 512);
    let tracks: Vec<_> = rig.heard.iter().map(|(_, output)| output.track).collect();
    assert_eq!(
        tracks,
        [2, 2, 2],
        "its change, and its note's start and end"
    );
}

#[test]
fn all_tracks_are_cleared_at_once() {
    let mut rig = Rig::playing();
    rig.schedule(&[
        note(1, 1.0, 60, 0.5),
        note(1, 2.0, 61, 0.5),
        note(2, 2.0, 62, 0.5),
        change(3, 2.0, 7, 1.0, 1.0),
    ]);
    rig.control.clear(ALL_TRACKS, 2.0);
    rig.run(3 * BEAT as usize, 512);
    assert_eq!(rig.heard.len(), 2, "only the note before the beat plays");
}

/// 0.3 is a little less than 0.1 + 0.2 in a computer. Left behind, the event would
/// play beside the one that replaces it.
#[test]
fn an_event_on_an_added_up_beat_is_cleared() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 0.3, 60, 0.1)]);
    rig.control.clear(1, 0.1 + 0.2);
    rig.run(BEAT as usize, 512);
    assert!(rig.heard.is_empty());
}

#[test]
fn a_beat_that_is_no_number_clears_nothing() {
    let mut rig = Rig::playing();
    rig.schedule(&[note(1, 1.0, 60, 0.5)]);
    assert!(!rig.control.clear(1, f64::NAN));
    rig.run(2 * BEAT as usize, 512);
    assert_eq!(rig.starts().len(), 1);
}
