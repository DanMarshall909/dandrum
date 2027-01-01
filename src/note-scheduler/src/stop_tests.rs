use crate::test_rig::*;
use crate::*;

/// Half a second at 48 kHz.
const FADE: u64 = 24_000;
const RETURN: u64 = 240;

fn require_level(rig: &Rig, frame: u64, expected: f64) {
    let level = f64::from(rig.levels[frame as usize]);
    assert!(
        (level - expected).abs() < 1.0e-6,
        "frame {frame}: {level} and not {expected}"
    );
}

#[test]
fn stop_drops_what_waits_and_fades_what_sounds() {
    for block in BLOCK_SIZES {
        let mut rig = Rig::playing();
        rig.schedule(&[
            note(1, 0.0, 60, 1.5), // would end during the fade
            note(1, 1.2, 62, 1.0),
            change(1, 1.2, 7, 1.0, 0.0),
        ]);
        rig.run(BEAT as usize, block);
        assert!(rig.control.stop());
        rig.run(2 * FADE as usize, block);

        let over = BEAT + FADE;
        let heard: Vec<_> = rig
            .heard
            .iter()
            .map(|(frame, output)| (*frame, output.kind))
            .collect();
        assert_eq!(
            heard,
            [
                (0, OutputKind::NoteStart),
                (over, OutputKind::NoteEnd),
                (over, OutputKind::FadeOver)
            ],
            "in blocks of {block}"
        );
        for frame in 0..BEAT {
            require_level(&rig, frame, 1.0);
        }
        for frame in 0..=FADE {
            require_level(&rig, BEAT + frame, 1.0 - frame as f64 / FADE as f64);
        }
        assert_eq!(rig.position(), 0.0);
    }
}

/// The host resets its tracks between two blocks, so tails must stay silent until then.
#[test]
fn the_level_returns_in_the_block_after_the_fade() {
    let mut rig = Rig::playing();
    rig.control.stop();
    rig.run(3 * 10_000, 10_000);
    for frame in FADE..30_000 {
        require_level(&rig, frame, 0.0);
    }
    rig.run(10_000, 10_000);
    for frame in 30_000..40_000 {
        require_level(&rig, frame, 1.0);
    }
}

#[test]
fn the_fade_lasts_half_a_second_at_any_rate() {
    let mut rig = Rig::new(44_100.0, 120.0);
    rig.control.play();
    rig.control.stop();
    rig.run(44_100, 512);
    assert_eq!(rig.heard.len(), 1);
    assert_eq!(rig.heard[0].0, 22_050);
}

#[test]
fn playback_stands_still_during_the_fade() {
    let mut rig = Rig::playing();
    rig.run(BEAT as usize, 512);
    rig.control.stop();
    rig.run(512, 512);
    let status = rig.control.status();
    assert_eq!((status.position, status.is_playing), (1.0, false));
}

#[test]
fn play_during_the_fade_starts_at_once_and_brings_the_level_back() {
    for block in BLOCK_SIZES {
        let mut rig = Rig::playing();
        rig.schedule(&[note(1, 0.0, 60, 8.0)]);
        rig.run(BEAT as usize, block);
        rig.control.stop();
        rig.run(4_800, block);
        rig.schedule(&[note(1, 0.0, 62, 1.0)]);
        rig.control.play();
        rig.run(2 * BEAT as usize, block);

        let again = BEAT + 4_800;
        assert_eq!(rig.ends(), [(again, 1, 60), (again + BEAT, 1, 62)]);
        assert_eq!(rig.starts(), [(0, 1, 60), (again, 1, 62)]);
        assert!(rig.notes(OutputKind::FadeOver).is_empty());
        for frame in 0..=RETURN {
            let level = 0.8 + 0.2 * frame as f64 / RETURN as f64;
            require_level(&rig, again + frame, level);
        }
        for frame in again + RETURN..rig.levels.len() as u64 {
            require_level(&rig, frame, 1.0);
        }
    }
}

#[test]
fn stop_before_the_level_is_back_fades_from_where_it_is() {
    let mut rig = Rig::playing();
    rig.control.stop();
    rig.run(12_000, 100); // to 0.5
    rig.control.play();
    rig.run(120, 120); // half way back
    rig.control.stop();
    rig.run(2 * FADE as usize, 120);
    for frame in 0..=FADE {
        let level = 0.75 * (1.0 - frame as f64 / FADE as f64);
        require_level(&rig, 12_120 + frame, level);
    }
}

#[test]
fn stop_again_drops_what_arrived_and_lets_the_fade_go_on() {
    let mut rig = Rig::playing();
    rig.control.stop();
    rig.run(12_000, 500);
    rig.schedule(&[note(1, 0.0, 60, 1.0)]);
    rig.control.stop();
    rig.run(24_000, 500);
    assert_eq!(rig.heard.len(), 1, "one fade");
    assert_eq!(rig.heard[0].0, FADE);
    rig.control.play();
    rig.run(BEAT as usize, 500);
    assert!(rig.starts().is_empty());
}

#[test]
fn stop_while_stopped_drops_what_waits_and_fades_nothing() {
    let mut rig = Rig::new(RATE, 120.0);
    rig.schedule(&[note(1, 0.0, 60, 1.0), change(1, 0.0, 7, 1.0, 1.0)]);
    rig.control.stop();
    rig.run(2 * FADE as usize, 512);
    rig.control.play();
    rig.run(BEAT as usize, 512);
    assert!(rig.heard.is_empty());
    assert!(rig.levels.iter().all(|level| *level == 1.0));
}

#[test]
fn what_is_scheduled_during_the_fade_waits_for_the_next_play() {
    let mut rig = Rig::playing();
    rig.run(BEAT as usize, 512);
    rig.control.stop();
    rig.schedule(&[note(1, 0.0, 60, 1.0)]);
    rig.run(2 * FADE as usize, 512);
    assert!(rig.starts().is_empty());
    rig.control.play();
    rig.run(512, 512);
    assert_eq!(rig.starts(), [(3 * BEAT, 1, 60)]);
    assert_eq!(rig.control.status().late_notes, 0);
}

#[test]
fn a_ramp_is_not_fitted_to_a_tempo_set_after_stop() {
    let mut rig = Rig::playing();
    rig.schedule(&[change(1, 0.0, 7, 1.0, 4.0)]);
    rig.run(512, 512);
    rig.control.stop();
    rig.control.set_tempo(60.0);
    rig.run(512, 512);
    assert_eq!(rig.heard.len(), 1);
}
