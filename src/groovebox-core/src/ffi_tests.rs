use super::*;
use crate::sequencer::NO_KNOB;

fn view_of(sequencer: *const Sequencer) -> View {
    view(unsafe { &*sequencer })
}
/// Takes text that the interface returned.
fn take(text: *mut c_char) -> String {
    let owned = unsafe { from_text(text) }
        .expect("there is text")
        .to_owned();
    unsafe { groovebox_text_free(text) };
    owned
}

#[test]
fn commands_change_the_view() {
    let sequencer = groovebox_sequencer_new();
    let send = |op, index, value| unsafe {
        groovebox_sequencer_command(sequencer, op, index, value);
    };
    for (op, index, value) in [
        (3, 1, 0.0),
        (4, 2, 0.0),
        (5, 3, 0.0),
        (7, 8, 0.0),
        (11, 4, 0.0),
        (12, 0, 90.0),
        (13, 0, 60.0),
        (14, 0, 0.0),
        (15, 0, 1.0),
        (16, 1, 9.0),
        (17, 1, 0.5),
        (18, 2, 33.0),
        (20, 2, 44.0),
        (6, 3, 0.0),
        (20, 0, 7.0),
        (23, 0, 55.0),
        (24, 0, 48.0),
        (19, 5, 0.0),
        (99, 0, 0.0),
        (3, -1, 0.0),
    ] {
        send(op, index, value);
    }
    let view = view_of(sequencer);
    assert_eq!((view.track, view.pattern, view.queued), (1, 2, NONE));
    assert_eq!((view.editing, view.learning), (3, 5));
    assert_eq!((view.tempo, view.swing), (90.0, 60.0));
    assert_eq!(
        (view.quantise, view.click, view.can_undo),
        (false, true, true)
    );
    assert_eq!((view.lengths[1], view.channels[1]), (8, 9));
    assert_eq!((view.volumes[1], view.muted[4]), (0.5, true));
    assert_eq!(view.used_patterns, 1 << 2);
    assert_eq!((view.controllers[2], view.knob_values[2]), (33, 44));
    assert_eq!((view.knob_values[0], view.knob_values[1]), (7, NONE));
    let expected = StepView {
        notes: 1,
        key: DEFAULT_KEY,
        velocity: 55,
        knobs: 1,
        ticks: 48,
    };
    assert_eq!(
        (view.steps[3], view.steps[4]),
        (expected, StepView::default())
    );
    for (op, index) in [(6, -1), (19, -1), (21, 0), (2, 0), (22, 0), (0, 0)] {
        send(op, index, 0.0);
    }
    let view = view_of(sequencer);
    assert_eq!((view.editing, view.learning), (NONE, NONE));
    assert!(view.is_playing && view.is_recording);
    assert_eq!((view.steps[3].knobs, view.playing_step[0]), (0, 0));
    for op in [1, 9, 10, 8] {
        send(op, 0, 0.0);
    }
    assert_eq!(view_of(sequencer).playing_step[0], NONE);
    unsafe { groovebox_sequencer_free(sequencer) };
}

#[test]
fn a_block_returns_its_events() {
    let sequencer = groovebox_sequencer_new();
    let input = MidiInput {
        frame: 3,
        bytes: [0x90, 60, 1],
    };
    let mut events = std::ptr::null();
    let count =
        unsafe { groovebox_sequencer_process(sequencer, 64, 48_000.0, &input, 1, &mut events) };
    let expected = Event {
        frame: 3,
        track: 0,
        knob: NO_KNOB,
        bytes: [0x90, 60, 1],
    };
    assert_eq!(unsafe { items(events, count) }, [expected]);
    let none = std::ptr::null();
    let count =
        unsafe { groovebox_sequencer_process(sequencer, 64, 48_000.0, none, 0, &mut events) };
    assert_eq!(count, 0);
    unsafe { groovebox_sequencer_free(sequencer) };
}

#[test]
fn a_project_is_saved_from_a_copy_and_opened() {
    let chain = r#"{"plugins":[],"assignments":[]}"#;
    let chains = format!("[{}]", [chain; TRACKS].join(","));
    let c_chains = CString::new(chains.as_str()).expect("plain text");
    let sequencer = groovebox_sequencer_new();
    unsafe {
        groovebox_sequencer_command(sequencer, 5, 3, 0.0);
        let copy = groovebox_sequencer_copy(sequencer);
        let yaml = groovebox_project_save(copy, c_chains.as_ptr(), null_mut());
        let mut opened_chains = null_mut();
        let opened = groovebox_project_open(yaml, &mut opened_chains, null_mut());
        assert_eq!((*opened).song(), (*sequencer).song());
        assert_eq!(take(opened_chains), chains);
        groovebox_text_free(yaml);
        for sequencer in [sequencer, copy, opened] {
            groovebox_sequencer_free(sequencer);
        }
    }
}

#[test]
fn failures_return_nothing_and_a_message() {
    let sequencer = groovebox_sequencer_new();
    let bad = c"nonsense".as_ptr();
    unsafe {
        let mut error = null_mut();
        assert!(groovebox_project_save(sequencer, bad, &mut error).is_null());
        assert!(take(error).contains("expected"));
        assert!(groovebox_project_open(bad, null_mut(), &mut error).is_null());
        assert!(take(error).contains("invalid type"));
        assert!(groovebox_project_open(std::ptr::null(), null_mut(), &mut error).is_null());
        assert_eq!(take(error), "no text was given");
        assert!(groovebox_clap_describe(bad, &mut error).is_null());
        assert!(take(error).starts_with("nonsense: "));
        assert!(groovebox_clap_open(bad, bad, null_mut()).is_null());
        groovebox_sequencer_free(sequencer);
        groovebox_sequencer_free(null_mut());
        groovebox_clap_free(null_mut());
        groovebox_text_free(null_mut());
    }
}

#[test]
fn the_arrangement_is_commanded_and_viewed_by_number() {
    let sequencer = groovebox_sequencer_new();
    let send = |op, index, value| unsafe {
        groovebox_sequencer_command(sequencer, op, index, value);
    };
    for (op, index, value) in [
        (4, 2, 0.0),
        (26, 0, 0.0),
        (26, 0, 0.0),
        (4, 6, 0.0),
        (26, 0, 0.0),
        (25, 0, 1.0),
        (0, 0, 0.0),
    ] {
        send(op, index, value);
    }
    let view = view_of(sequencer);
    assert_eq!(
        (view.is_following, view.section, view.section_count),
        (true, 0, 2)
    );
    assert_eq!((view.is_playing, view.pattern), (true, 2));
    let section = |pattern, repeats| SectionView { pattern, repeats };
    assert_eq!(
        view.sections[..3],
        [section(2, 2), section(6, 1), section(0, 0)]
    );

    send(25, 0, 0.0);
    send(27, 0, 0.0);
    let view = view_of(sequencer);
    assert_eq!(
        (view.is_following, view.section, view.section_count),
        (false, NONE, 0)
    );
    assert_eq!(view.sections[0], section(0, 0));
    unsafe { groovebox_sequencer_free(sequencer) };
}
