use crate::test_rig::*;
use crate::*;

const CUTOFF: u32 = 7;

/// What a track makes of the changes it is given, as the Patch Player does: a ramp
/// moves evenly from the value the control has. Plain changes jump here; the glide
/// is the patch's own.
fn value_at(rig: &Rig, frame: u64) -> f32 {
    let (mut value, mut from, mut start, mut frames) = (0.0, 0.0, 0, 0);
    let at = |from: f32, to: f32, start: u64, frames: u32, now: u64| {
        let done = (now - start) as f64 / f64::from(frames.max(1));
        from + (to - from)
            * if frames == 0 {
                1.0
            } else {
                done.min(1.0) as f32
            }
    };
    for (changed, output) in rig.heard.iter().filter(|(changed, _)| *changed <= frame) {
        assert_eq!(output.number, CUTOFF);
        from = at(from, value, start, frames, *changed);
        if output.kind == OutputKind::RampEnd {
            (value, start, frames) = (from, *changed, 0);
            continue;
        }
        assert_eq!(output.kind, OutputKind::Change);
        (value, start, frames) = (output.value, *changed, output.ramp_frames);
    }
    at(from, value, start, frames, frame)
}

#[test]
fn a_change_is_given_on_its_frame_at_every_block_size() {
    for block in BLOCK_SIZES {
        let mut rig = Rig::playing();
        rig.schedule(&[change(3, 1.0, CUTOFF, -0.25, 0.0)]);
        rig.run(2 * BEAT as usize, block);
        let expected = Output {
            frame: (BEAT % block as u64) as u32,
            kind: OutputKind::Change,
            track: 3,
            number: CUTOFF,
            value: -0.25,
            ramp_frames: 0,
        };
        assert_eq!(rig.heard, [(BEAT, expected)], "in blocks of {block}");
    }
}

#[test]
fn a_ramp_over_a_bar_moves_evenly() {
    for block in BLOCK_SIZES {
        let mut rig = Rig::playing();
        rig.schedule(&[change(1, 0.0, CUTOFF, 1.0, 4.0)]);
        rig.run(5 * BEAT as usize, block);
        assert_eq!(rig.heard.len(), 1, "one event, and not hundreds");
        assert_eq!(value_at(&rig, 0), 0.0);
        assert_eq!(value_at(&rig, 2 * BEAT), 0.5);
        assert_eq!(value_at(&rig, 4 * BEAT), 1.0);
    }
}

#[test]
fn a_ramp_that_starts_inside_a_block_has_its_whole_length() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(1, 1.0, CUTOFF, 1.0, 1.0)]);
    rig.run(3 * BEAT as usize, 511);
    assert_eq!(rig.heard[0].1.ramp_frames, BEAT as u32);
    assert_eq!(value_at(&rig, BEAT), 0.0);
    assert_eq!(value_at(&rig, 2 * BEAT), 1.0);
}

#[test]
fn even_the_shortest_ramp_is_a_ramp() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(1, 0.0, CUTOFF, 1.0, 1.0e-9)]);
    rig.run(100, 64);
    assert_eq!(rig.heard[0].1.ramp_frames, 1);
}

/// A host in C++ counts frames in an `int`.
#[test]
fn even_the_longest_ramp_fits_a_signed_number() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(1, 0.0, CUTOFF, 1.0, 1.0e6)]);
    rig.run(64, 64);
    assert_eq!(rig.heard[0].1.ramp_frames, i32::MAX as u32);
}

#[test]
fn a_ramp_keeps_to_its_beats_when_the_tempo_changes() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(1, 0.0, CUTOFF, 1.0, 4.0)]);
    rig.run(2 * BEAT as usize, 512);
    rig.control.set_tempo(60.0);
    rig.run(5 * BEAT as usize, 512);
    assert_eq!(value_at(&rig, 2 * BEAT), 0.5, "beat 2, at the old tempo");
    assert_eq!(value_at(&rig, 4 * BEAT), 0.75, "beat 3, at the new one");
    assert_eq!(value_at(&rig, 6 * BEAT), 1.0, "beat 4");
}

#[test]
fn a_ramp_that_is_over_is_not_given_again() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(1, 0.0, CUTOFF, 1.0, 1.0)]);
    rig.run(BEAT as usize, 512);
    rig.control.set_tempo(60.0);
    rig.run(BEAT as usize, 512);
    assert_eq!(rig.heard.len(), 1);
}

#[test]
fn a_later_change_of_the_same_control_replaces_a_ramp() {
    let mut rig = Rig::playing();
    rig.schedule(&[
        change(1, 0.0, CUTOFF, 1.0, 4.0),
        change(1, 1.0, CUTOFF, 0.25, 0.0),
        // Neither of these is the same control on the same track.
        change(1, 0.0, CUTOFF + 1, 1.0, 4.0),
        change(2, 0.0, CUTOFF, 1.0, 4.0),
    ]);
    rig.run(2 * BEAT as usize, 512);
    rig.heard.clear();
    rig.control.set_tempo(60.0);
    rig.run(512, 512);
    let given: Vec<_> = rig
        .heard
        .iter()
        .map(|(_, output)| (output.track, output.number, output.ramp_frames))
        .collect();
    assert_eq!(
        given,
        [
            (1, CUTOFF + 1, 4 * BEAT as u32),
            (2, CUTOFF, 4 * BEAT as u32)
        ],
        "only ramps that still move are fitted to the new tempo"
    );
}

#[test]
fn stop_and_play_end_a_ramp_where_it_is() {
    let ways: [fn(&mut Control) -> bool; 2] = [Control::stop, Control::play];
    for way in ways {
        for block in BLOCK_SIZES {
            let mut rig = Rig::playing();
            rig.schedule(&[change(3, 0.0, CUTOFF, 1.0, 4.0)]);
            rig.run(2 * BEAT as usize, block);
            assert!(way(&mut rig.control));
            rig.run(BEAT as usize / 2, block);
            rig.control.play();
            rig.control.set_tempo(60.0);
            rig.run(6 * BEAT as usize, block);
            let ends: Vec<_> = rig.heard[1..].to_vec();
            let end = Output {
                frame: 0,
                kind: OutputKind::RampEnd,
                track: 3,
                number: CUTOFF,
                value: 0.0,
                ramp_frames: 0,
            };
            assert_eq!(ends, [(2 * BEAT, end)], "once, in blocks of {block}");
            assert_eq!(value_at(&rig, 2 * BEAT), 0.5);
            assert_eq!(value_at(&rig, 8 * BEAT), 0.5);
        }
    }
}

#[test]
fn a_ramp_that_is_over_is_not_ended_again() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(1, 0.0, CUTOFF, 1.0, 1.0)]);
    rig.run(BEAT as usize, 512);
    rig.control.stop();
    rig.run(512, 512);
    assert_eq!(rig.heard.len(), 1);
}

#[test]
fn a_change_comes_before_a_note_on_the_same_frame() {
    // The second pair is not on one beat, but falls on one frame.
    for change_beat in [1.0, 1.000_000_1] {
        let note_beat = if change_beat == 1.0 {
            1.0
        } else {
            1.000_000_05
        };
        let mut rig = Rig::playing();
        rig.schedule(&[
            note(1, 0.0, 60, note_beat),
            note(1, note_beat, 62, 1.0),
            change(1, change_beat, CUTOFF, 1.0, 0.0),
        ]);
        rig.run(BEAT as usize + 2, 512);
        let heard: Vec<_> = rig.heard[1..]
            .iter()
            .map(|(frame, output)| (*frame, output.kind))
            .collect();
        let frame = heard[0].0;
        assert_eq!(
            heard,
            [
                (frame, OutputKind::NoteEnd),
                (frame, OutputKind::Change),
                (frame, OutputKind::NoteStart)
            ]
        );
    }
}

#[test]
fn the_last_of_two_changes_on_one_beat_is_given_last() {
    let mut rig = Rig::playing();
    rig.schedule(&[
        change(1, 1.0, CUTOFF, 0.25, 0.0),
        change(1, 1.0, CUTOFF, 0.75, 0.0),
    ]);
    rig.run(2 * BEAT as usize, 512);
    let values: Vec<_> = rig.heard.iter().map(|(_, output)| output.value).collect();
    assert_eq!(values, [0.25, 0.75]);
}

#[test]
fn a_change_that_makes_no_sense_is_refused() {
    let mut rig = Rig::playing();
    for event in [
        change(1, 1.0, CUTOFF, f32::NAN, 0.0),
        change(1, 1.0, CUTOFF, f32::INFINITY, 0.0),
        change(1, 1.0, CUTOFF, 1.0, -1.0),
        change(1, 1.0, CUTOFF, 1.0, f64::NAN),
        change(1, 1.0, CUTOFF, 1.0, f64::INFINITY),
        change(1, -1.0, CUTOFF, 1.0, 0.0),
    ] {
        assert_eq!(rig.control.schedule(&[event]), 0, "{event:?}");
    }
    rig.run(2 * BEAT as usize, 512);
    assert!(rig.heard.is_empty());
}
