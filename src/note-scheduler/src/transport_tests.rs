use crate::test_rig::*;
use crate::*;

#[test]
fn the_position_follows_the_frames() {
    let mut rig = Rig::playing();
    rig.run(48_000, 512);
    assert_eq!(rig.position(), 2.0);
    assert!(rig.control.status().is_playing);
}

#[test]
fn a_tempo_change_counts_from_its_frame() {
    let mut rig = Rig::playing();
    rig.run(48_000, 512);
    assert!(rig.control.set_tempo(60.0));
    rig.run(48_000, 512);
    assert_eq!(rig.position(), 3.0);
}

#[test]
fn an_uneven_tempo_gives_one_position_at_every_block_size() {
    const TEN_MINUTES: usize = 44_100 * 600;
    let position = |block| {
        let mut rig = Rig::new(44_100.0, 130.0);
        rig.control.play();
        rig.run(TEN_MINUTES, block);
        rig.position()
    };
    assert_eq!(position(64), 1300.0, "ten minutes at 130 beats per minute");
    assert_eq!(position(64), position(511), "the block size moves nothing");
}

#[test]
fn the_position_stays_at_0_until_play() {
    let mut rig = Rig::new(RATE, 120.0);
    rig.run(48_000, 512);
    assert_eq!(rig.position(), 0.0);
    assert!(!rig.control.status().is_playing);
}

#[test]
fn play_while_playing_starts_again_from_0() {
    let mut rig = Rig::playing();
    rig.run(36_000, 512);
    rig.control.play();
    rig.run(24_000, 512);
    assert_eq!(rig.position(), 1.0);
}

#[test]
fn a_tempo_out_of_range_is_refused_and_the_old_one_stays() {
    let mut rig = Rig::playing();
    for tempo in [19.9, 300.1, f64::NAN] {
        assert!(!rig.control.set_tempo(tempo), "{tempo} is out of range");
    }
    rig.run(48_000, 512);
    assert_eq!(rig.position(), 2.0);
    for tempo in [MINIMUM_TEMPO, MAXIMUM_TEMPO] {
        assert!(rig.control.set_tempo(tempo), "{tempo} is in range");
    }
}

#[test]
fn a_new_scheduler_plays_at_120() {
    let (mut control, mut player) = scheduler(RATE).unwrap();
    control.play();
    player.render(&mut [0.0; 24_000]);
    assert_eq!(control.status().position, 1.0);
}

#[test]
fn a_sample_rate_must_be_a_positive_number() {
    for rate in [0.0, -48_000.0, f64::NAN, f64::INFINITY] {
        assert!(scheduler(rate).is_none(), "{rate} is no sample rate");
    }
}

#[test]
fn a_block_without_frames_moves_nothing() {
    let mut rig = Rig::playing();
    rig.player.render(&mut []);
    rig.schedule(&[note(1, 0.0, 60, 1.0)]);
    rig.run(512, 512);
    assert_eq!(rig.starts(), [(0, 1, 60)]);
    assert_eq!(rig.control.status().late_notes, 0);
}

#[test]
fn a_block_says_where_it_lies() {
    let (mut control, mut player) = scheduler(RATE).unwrap();
    let render = |player: &mut Player| {
        player.render(&mut [0.0; 24_000]);
        player.clock()
    };
    let still = |beat| Clock {
        beat,
        beats_per_frame: 0.0,
    };
    assert_eq!(render(&mut player), still(0.0));
    control.play();
    control.set_tempo(60.0);
    let moving = |beat| Clock {
        beat,
        beats_per_frame: 1.0 / RATE,
    };
    assert_eq!(
        render(&mut player),
        moving(0.0),
        "Play counts from the block it is taken in"
    );
    assert_eq!(render(&mut player), moving(0.5));
    control.stop();
    assert_eq!(
        render(&mut player),
        still(1.0),
        "it stands still while it fades"
    );
}

#[test]
fn another_sample_rate_moves_nothing_off_its_beat() {
    let mut rig = Rig::playing();
    rig.schedule(&[
        note(0, 0.0, 60, 2.0),
        note(0, 3.0, 62, 1.0),
        change(0, 0.0, 5, 1.0, 4.0),
    ]);
    rig.run(24_000, 512); // a beat
    rig.player.set_sample_rate(96_000.0);
    assert_eq!(rig.position(), 1.0);
    rig.run(4 * 48_000, 512);
    assert_eq!(rig.position(), 5.0, "a beat is 48,000 frames now");
    assert_eq!(
        rig.starts(),
        [(0, 0, 60), (24_000, 0, 60), (24_000 + 96_000, 0, 62)],
        "what sounds starts once more, as its track is made anew"
    );
    assert_eq!(
        rig.ends(),
        [(24_000 + 48_000, 0, 60), (24_000 + 144_000, 0, 62)]
    );
    let ramps = rig
        .heard
        .iter()
        .filter(|(_, output)| output.kind == OutputKind::Change);
    let ramps: Vec<_> = ramps
        .map(|(frame, output)| (*frame, output.ramp_frames))
        .collect();
    assert_eq!(
        ramps,
        [(0, 96_000), (24_000, 144_000)],
        "what is left of it is fitted"
    );

    rig.control.stop();
    rig.run(96_000, 512);
    let from = 24_000 + 4 * 48_000;
    assert_eq!(rig.levels[from + 24_000], 0.5, "half of half a second");
}

#[test]
fn a_ramp_is_given_once_more_when_asked_for() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(0, 0.0, 5, 1.0, 4.0), note(0, 0.0, 60, 4.0)]);
    rig.run(48_000, 512); // two beats
    rig.player.repeat_ramps();
    rig.run(512, 512);
    let (frame, given) = *rig.heard.last().unwrap();
    assert_eq!((frame, given.kind), (48_000, OutputKind::Change));
    assert_eq!((given.value, given.ramp_frames), (1.0, 48_000));
    assert_eq!(rig.starts().len(), 1, "and no note");
}

#[test]
fn a_control_that_a_hand_has_taken_is_left_to_it() {
    let moved = |rig: &Rig| rig.heard.iter().filter(|(frame, _)| *frame >= BEAT).count();
    let mut rig = Rig::playing();
    rig.schedule(&[
        change(0, 0.0, 5, 1.0, 4.0),
        change(0, 0.0, 6, 1.0, 4.0),
        change(1, 0.0, 5, 1.0, 4.0),
    ]);
    rig.run(24_000, 480);
    rig.player.take_over(0, 5, u32::MAX);
    assert!(rig.control.set_tempo(100.0));
    rig.run(480, 480);
    assert_eq!(moved(&rig), 2, "the tempo bends the other two alone");
    assert!(rig.control.stop());
    rig.run(480, 480);
    assert_eq!(moved(&rig), 4, "and Stop holds them alone");
}

#[test]
fn a_ramp_that_begins_after_the_hand_goes_on() {
    for (hand, is_left) in [(99, 1), (100, 0), (101, 0)] {
        let mut rig = Rig::playing();
        rig.schedule(&[change(0, 580.0 / BEAT as f64, 5, 1.0, 4.0)]); // on frame 100 of the second block
        rig.run(960, 480);
        rig.player.take_over(0, 5, hand);
        rig.player.repeat_ramps();
        let before = rig.heard.len();
        rig.run(480, 480);
        assert_eq!(rig.heard.len() - before, is_left, "moved on frame {hand}");
    }
}
