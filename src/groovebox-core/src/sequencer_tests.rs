use super::*;

const RATE: f64 = 48_000.0;
/// At 120 beats per minute and 48 kHz.
const STEP: u32 = 6_000;
const LOOP: u32 = STEP * 16;
const KEY: u8 = 48;

fn note(key: u8) -> Note {
    Note {
        key,
        velocity: 90,
        nudge: 0,
        ticks: TICKS_PER_STEP as u16,
    }
}

fn song(notes: &[(usize, usize, Note)]) -> Song {
    let mut song = Song::default();
    for (track, step, note) in notes {
        song.patterns[0].tracks[*track].steps[*step].put(*note);
    }
    song
}

fn playing(song: Song) -> Sequencer {
    let mut sequencer = Sequencer::new(song);
    sequencer.command(Command::Play);
    sequencer
}

fn on(frame: u32, key: u8) -> MidiInput {
    MidiInput {
        frame,
        bytes: [NOTE_ON, key, 77],
    }
}
fn off(frame: u32, key: u8) -> MidiInput {
    MidiInput {
        frame,
        bytes: [NOTE_OFF, key, 0],
    }
}
fn cc(frame: u32, number: u8, value: u8) -> MidiInput {
    MidiInput {
        frame,
        bytes: [CONTROL_CHANGE, number, value],
    }
}

/// Runs in blocks, with input at frames from the start of the run, and returns
/// the frame, track and message of every event.
fn run_in_blocks(
    sequencer: &mut Sequencer,
    frames: u32,
    block: u32,
    input: &[MidiInput],
) -> Vec<(u32, u8, [u8; 3])> {
    let mut events = Vec::new();
    let mut start = 0;
    while start < frames {
        let size = block.min(frames - start);
        let messages: Vec<_> = input
            .iter()
            .filter(|m| (start..start + size).contains(&m.frame))
            .map(|m| MidiInput {
                frame: m.frame - start,
                ..*m
            })
            .collect();
        for event in sequencer.process(size, RATE, &messages) {
            events.push((start + event.frame, event.track, event.bytes));
        }
        start += size;
    }
    events
}

fn run(sequencer: &mut Sequencer, frames: u32, input: &[MidiInput]) -> Vec<(u32, u8, [u8; 3])> {
    run_in_blocks(sequencer, frames, 480, input)
}

/// The start frame and key of the notes on one track.
fn starts(events: &[(u32, u8, [u8; 3])], track: u8) -> Vec<(u32, u8)> {
    events
        .iter()
        .filter(|(_, t, bytes)| *t == track && bytes[0] & STATUS_MASK == NOTE_ON)
        .map(|(frame, _, bytes)| (*frame, bytes[1]))
        .collect()
}
fn controls(events: &[(u32, u8, [u8; 3])]) -> Vec<(u32, u8, u8)> {
    events
        .iter()
        .filter(|(_, _, bytes)| bytes[0] & STATUS_MASK == CONTROL_CHANGE)
        .map(|(frame, _, bytes)| (*frame, bytes[1], bytes[2]))
        .collect()
}

#[test]
fn a_pattern_repeats_in_time_at_any_block_size() {
    for block in [1, 64, 511, 4096, LOOP * 3] {
        let mut sequencer = playing(song(&[(0, 0, note(KEY)), (1, 5, note(50))]));
        let events = run_in_blocks(&mut sequencer, LOOP * 2 + 1, block, &[]);
        assert_eq!(
            events,
            [
                (0, 0, [0x90, KEY, 90]),
                (STEP, 0, [0x80, KEY, 0]),
                (STEP * 5, 1, [0x91, 50, 90]),
                (STEP * 6, 1, [0x81, 50, 0]),
                (LOOP, 0, [0x90, KEY, 90]),
                (LOOP + STEP, 0, [0x80, KEY, 0]),
                (LOOP + STEP * 5, 1, [0x91, 50, 90]),
                (LOOP + STEP * 6, 1, [0x81, 50, 0]),
                (LOOP * 2, 0, [0x90, KEY, 90]),
            ],
            "block size {block}"
        );
    }
}

#[test]
fn time_does_not_drift_at_an_awkward_tempo() {
    let mut song = song(&[(0, 0, note(KEY))]);
    song.tempo = 133.7;
    let mut sequencer = playing(song);
    let loops = 200;
    let frames_per_loop = 4.0 * 60.0 / 133.7 * RATE;
    let events = run(
        &mut sequencer,
        (frames_per_loop * f64::from(loops)) as u32,
        &[],
    );
    let starts = starts(&events, 0);
    assert_eq!(starts.len(), loops as usize);
    for (index, (frame, _)) in starts.iter().enumerate() {
        let expected = (index as f64 * frames_per_loop).ceil();
        assert!(
            (f64::from(*frame) - expected).abs() <= 1.0,
            "loop {index} starts at {frame}, not {expected}"
        );
    }
}

#[test]
fn tracks_repeat_after_their_own_number_of_steps() {
    let mut song = song(&[(0, 0, note(KEY)), (1, 0, note(50))]);
    song.patterns[0].tracks[1].length = 12;
    let events = run(&mut playing(song), LOOP * 2, &[]);
    assert_eq!(starts(&events, 0), [(0, KEY), (LOOP, KEY)]);
    assert_eq!(
        starts(&events, 1),
        [(0, 50), (STEP * 12, 50), (STEP * 24, 50)]
    );
}

#[test]
fn a_chosen_pattern_waits_for_the_end_of_the_loop() {
    let mut song = song(&[(0, 0, note(KEY)), (0, 15, note(49))]);
    song.patterns[3].tracks[0].steps[0].put(note(60));
    let mut sequencer = playing(song);
    run(&mut sequencer, STEP * 4, &[]);
    sequencer.command(Command::SelectPattern(3));
    assert_eq!((sequencer.pattern(), sequencer.queued()), (0, Some(3)));
    let events = run(&mut sequencer, LOOP, &[]);
    assert_eq!(starts(&events, 0), [(STEP * 11, 49), (STEP * 12, 60)]);
    assert_eq!((sequencer.pattern(), sequencer.queued()), (3, None));
}

#[test]
fn choosing_the_playing_pattern_cancels_a_change() {
    let mut sequencer = playing(Song::default());
    sequencer.command(Command::SelectPattern(3));
    sequencer.command(Command::SelectPattern(0));
    assert_eq!(sequencer.queued(), None);
    sequencer.command(Command::SelectPattern(3));
    sequencer.command(Command::Stop);
    assert_eq!((sequencer.pattern(), sequencer.queued()), (3, None));
}

#[test]
fn full_swing_delays_every_second_step_by_half_a_step() {
    let notes: Vec<_> = (0..4).map(|step| (0, step, note(KEY))).collect();
    let mut sequencer = playing(song(&notes));
    sequencer.command(Command::SetSwing(75.0));
    let frames: Vec<_> = starts(&run(&mut sequencer, STEP * 5, &[]), 0)
        .iter()
        .map(|(frame, _)| *frame)
        .collect();
    assert_eq!(frames, [0, STEP * 3 / 2, STEP * 2, STEP * 7 / 2]);
}

#[test]
fn stopping_ends_a_sounding_note_at_once() {
    let mut sequencer = playing(song(&[(0, 0, note(KEY))]));
    run(&mut sequencer, 100, &[]);
    sequencer.command(Command::Stop);
    assert_eq!(run(&mut sequencer, LOOP, &[]), [(0, 0, [0x80, KEY, 0])]);
    assert_eq!(sequencer.current_step(0), None);
}

#[test]
fn muting_ends_a_sounding_note_and_silences_the_track() {
    let mut sequencer = playing(song(&[(0, 0, note(KEY)), (1, 0, note(50))]));
    run(&mut sequencer, 100, &[]);
    sequencer.command(Command::ToggleMute(0));
    let events = run(&mut sequencer, LOOP, &[]);
    assert_eq!(events[0], (0, 0, [0x80, KEY, 0]));
    assert_eq!(starts(&events, 0), []);
    assert_eq!(starts(&events, 1), [(LOOP - 100, 50)]);
}

#[test]
fn a_note_ends_on_the_channel_it_started_on() {
    let mut sequencer = playing(song(&[(0, 0, note(KEY))]));
    run(&mut sequencer, 100, &[]);
    sequencer.command(Command::SetChannel(0, 9));
    let events = run(&mut sequencer, LOOP, &[]);
    assert_eq!(events[0].2, [0x80, KEY, 0]);
    assert_eq!(events[1].2, [0x99, KEY, 90]);
}

#[test]
fn a_repeated_note_ends_before_it_starts_again() {
    let long = Note {
        ticks: 300,
        ..note(KEY)
    };
    let events = run(
        &mut playing(song(&[(0, 0, long), (0, 1, note(KEY))])),
        STEP * 4,
        &[],
    );
    assert_eq!(
        events,
        [
            (0, 0, [0x90, KEY, 90]),
            (STEP, 0, [0x80, KEY, 0]),
            (STEP, 0, [0x90, KEY, 90]),
            (STEP * 2, 0, [0x80, KEY, 0]),
        ]
    );
}

#[test]
fn every_note_ends_when_more_play_than_can_be_tracked() {
    let mut song = Song::default();
    for track in &mut song.patterns[0].tracks {
        for step in 0..16 {
            for key in 0..NOTES_PER_STEP as u8 {
                track.steps[step].put(Note {
                    key: step as u8 * 8 + key,
                    ticks: MAX_NOTE_TICKS,
                    ..note(0)
                });
            }
        }
    }
    let mut sequencer = playing(song);
    // One block for the whole loop also fills the list of events.
    let mut events = run_in_blocks(&mut sequencer, LOOP * 4, LOOP * 4, &[]);
    sequencer.command(Command::Stop);
    events.extend(run(&mut sequencer, 64, &[]));
    let mut sounding = std::collections::BTreeSet::new();
    for (_, track, bytes) in events {
        if bytes[0] & STATUS_MASK == NOTE_ON {
            assert!(sounding.insert((track, bytes[1])), "started twice");
        } else {
            assert!(sounding.remove(&(track, bytes[1])), "ended twice");
        }
    }
    assert!(sounding.is_empty(), "left sounding: {sounding:?}");
}

#[test]
fn a_held_key_ends_on_the_track_where_it_started() {
    let mut sequencer = Sequencer::new(Song::default());
    assert_eq!(
        run(&mut sequencer, 64, &[on(5, KEY)]),
        [(5, 0, [0x90, KEY, 77])]
    );
    sequencer.command(Command::SelectTrack(2));
    assert_eq!(
        run(&mut sequencer, 64, &[off(7, KEY)]),
        [(7, 0, [0x80, KEY, 0])]
    );
}

#[test]
fn a_note_on_without_velocity_is_a_release_and_junk_is_ignored() {
    let mut sequencer = Sequencer::new(Song::default());
    let release = MidiInput {
        frame: 9,
        bytes: [NOTE_ON, KEY, 0],
    };
    let junk =
        [[0x12, 1, 1], [0xF8, 0, 0], [NOTE_ON, 200, 1]].map(|bytes| MidiInput { frame: 10, bytes });
    let input = [on(5, KEY), release, junk[0], junk[1], junk[2], off(11, 3)];
    let events = run(&mut sequencer, 64, &input);
    assert_eq!(events, [(5, 0, [0x90, KEY, 77]), (9, 0, [0x80, KEY, 0])]);
}

#[test]
fn other_messages_go_to_the_selected_track() {
    let mut sequencer = Sequencer::new(Song::default());
    sequencer.command(Command::SelectTrack(3));
    let bend = MidiInput {
        frame: 1,
        bytes: [0xE0, 12, 64],
    };
    assert_eq!(
        run(&mut sequencer, 64, &[bend, cc(2, 64, 127)]),
        [(1, 3, [0xE3, 12, 64]), (2, 3, [0xB3, 64, 127])]
    );
}

fn recording(song: Song) -> Sequencer {
    let mut sequencer = playing(song);
    sequencer.command(Command::ToggleRecord);
    sequencer
}

fn step(sequencer: &Sequencer, index: usize) -> Step {
    sequencer.song().patterns[sequencer.pattern()].tracks[sequencer.track()].steps[index]
}

#[test]
fn live_keys_are_recorded_on_the_nearest_step_and_heard_once() {
    // Step 4 is played early and released before it, step 8 is played late.
    let mut sequencer = recording(Song::default());
    let input = [
        on(STEP * 4 - 1000, KEY),
        off(STEP * 4 - 500, KEY),
        on(STEP * 8 + 1000, 50),
        off(STEP * 8 + 1000 + STEP * 2, 50),
    ];
    let first = run(&mut sequencer, LOOP, &input);
    assert_eq!(
        starts(&first, 0),
        [(STEP * 4 - 1000, KEY), (STEP * 8 + 1000, 50)]
    );
    assert_eq!(
        step(&sequencer, 4).notes(),
        [Note {
            key: KEY,
            velocity: 77,
            nudge: 0,
            ticks: 8
        }]
    );
    assert_eq!(
        step(&sequencer, 8).notes(),
        [Note {
            key: 50,
            velocity: 77,
            nudge: 0,
            ticks: 192
        }]
    );
    let second = run(&mut sequencer, LOOP, &[]);
    assert_eq!(starts(&second, 0), [(STEP * 4, KEY), (STEP * 8, 50)]);
}

#[test]
fn a_key_played_just_before_the_loop_is_recorded_on_its_first_step() {
    let mut sequencer = recording(Song::default());
    let input = [on(LOOP - 900, KEY), off(LOOP + 900, KEY)];
    let events = run(&mut sequencer, LOOP * 2 + 10, &input);
    assert_eq!(starts(&events, 0), [(LOOP - 900, KEY), (LOOP * 2, KEY)]);
}

#[test]
fn a_key_held_past_the_whole_loop_is_not_interrupted() {
    let mut sequencer = recording(Song::default());
    let events = run(
        &mut sequencer,
        LOOP * 2,
        &[on(0, KEY), off(LOOP + 100, KEY)],
    );
    assert_eq!(
        events,
        [(0, 0, [0x90, KEY, 77]), (LOOP + 100, 0, [0x80, KEY, 0]),]
    );
    assert_eq!(
        step(&sequencer, 0).notes()[0].ticks,
        16 * TICKS_PER_STEP as u16,
        "no longer than the loop"
    );
}

#[test]
fn without_quantise_a_note_plays_back_as_it_was_played() {
    let mut sequencer = recording(Song::default());
    sequencer.command(Command::SetQuantise(false));
    // 16 ticks late, and 16 ticks early.
    let input = [
        on(STEP * 2 + 1000, KEY),
        off(STEP * 3, KEY),
        on(STEP * 6 - 1000, 50),
        off(STEP * 6, 50),
    ];
    run(&mut sequencer, LOOP, &input);
    assert_eq!(step(&sequencer, 2).notes()[0].nudge, 16);
    assert_eq!(step(&sequencer, 6).notes()[0].nudge, -16);
    let second = run(&mut sequencer, LOOP, &[]);
    assert_eq!(
        starts(&second, 0),
        [(STEP * 2 + 1000, KEY), (STEP * 6 - 1000, 50)]
    );
}

#[test]
fn an_early_first_step_plays_at_the_start_and_then_early() {
    let early = Note {
        nudge: -16,
        ..note(KEY)
    };
    let events = run(&mut playing(song(&[(0, 0, early)])), LOOP * 2, &[]);
    assert_eq!(
        starts(&events, 0),
        [(0, KEY), (LOOP - 1000, KEY), (LOOP * 2 - 1000, KEY)]
    );
}

#[test]
fn a_chord_is_recorded_on_the_current_step_when_stopped() {
    let mut sequencer = Sequencer::new(song(&[(0, 0, note(30))]));
    sequencer.command(Command::ToggleRecord);
    assert_eq!(sequencer.editing(), Some(0));
    run(&mut sequencer, 64, &[on(0, 60), on(1, 64), off(2, 60)]);
    assert_eq!(sequencer.editing(), Some(0), "a key is still down");
    run(&mut sequencer, 64, &[off(0, 64)]);
    assert_eq!(sequencer.editing(), Some(1));
    let keys: Vec<_> = step(&sequencer, 0).notes().iter().map(|n| n.key).collect();
    assert_eq!(keys, [60, 64], "the chord replaces the old note");
    sequencer.command(Command::Rest);
    run(&mut sequencer, 64, &[on(0, 67), off(1, 67)]);
    assert!(step(&sequencer, 1).is_empty());
    assert_eq!(step(&sequencer, 2).notes()[0].key, 67);
    sequencer.command(Command::ToggleRecord);
    assert_eq!(sequencer.editing(), None);
}

#[test]
fn step_recording_wraps_at_the_length_of_the_track() {
    let mut sequencer = Sequencer::new(Song::default());
    sequencer.command(Command::SetLength(2));
    sequencer.command(Command::ToggleRecord);
    run(
        &mut sequencer,
        64,
        &[on(0, 60), off(1, 60), on(2, 61), off(3, 61)],
    );
    assert_eq!(sequencer.editing(), Some(0));
}

#[test]
fn undo_removes_a_recording_and_a_second_undo_restores_it() {
    let before = song(&[(0, 2, note(KEY))]);
    let mut sequencer = Sequencer::new(before.clone());
    assert!(!sequencer.can_undo());
    sequencer.command(Command::Undo);
    sequencer.command(Command::Play);
    sequencer.command(Command::ToggleRecord);
    run(&mut sequencer, LOOP, &[on(STEP * 4, 60), off(STEP * 5, 60)]);
    let recorded = sequencer.song().clone();
    assert_ne!(recorded, before);
    sequencer.command(Command::Undo);
    assert_eq!(*sequencer.song(), before);
    sequencer.command(Command::Undo);
    assert_eq!(*sequencer.song(), recorded);
}

#[test]
fn a_recorded_controller_is_stored_on_the_steps_that_pass() {
    let mut sequencer = recording(Song::default());
    let cutoff = DEFAULT_CONTROLLERS[0];
    let input = [cc(10, cutoff, 20), cc(STEP * 2 + 10, cutoff, 90)];
    let first = run(&mut sequencer, LOOP, &input);
    let own = 20;
    assert_eq!(
        controls(&first),
        [
            (10, cutoff, 20),
            (STEP * 2 + 10, cutoff, 90),
            (STEP * 7, cutoff, own),
        ],
        "sent as it moves, then back to its own value a beat after it stops"
    );
    let stored: Vec<_> = (0..8).map(|i| step(&sequencer, i).locks[0]).collect();
    let (low, high) = (Some(20), Some(90));
    assert_eq!(stored, [low, low, high, high, high, high, high, None]);
    let second = run(&mut sequencer, LOOP, &[]);
    assert_eq!(
        controls(&second),
        [(STEP * 2, cutoff, 90), (STEP * 7, cutoff, own)]
    );
}

#[test]
fn a_value_on_one_step_returns_to_the_knobs_own_value_before_its_note() {
    let mut sequencer = Sequencer::new(song(&[(0, 4, note(KEY))]));
    sequencer.command(Command::TurnKnob(1, 30));
    sequencer.command(Command::EditStep(Some(4)));
    sequencer.command(Command::TurnKnob(1, 100));
    assert_eq!(sequencer.knob_value(1), Some(100));
    sequencer.command(Command::EditStep(None));
    assert_eq!(sequencer.knob_value(1), Some(30));
    run(&mut sequencer, 64, &[]);
    sequencer.command(Command::Play);
    let number = DEFAULT_CONTROLLERS[1];
    assert_eq!(
        run(&mut sequencer, LOOP, &[]),
        [
            (0, 0, [0xB0, number, 30]),
            (STEP * 4, 0, [0xB0, number, 100]),
            (STEP * 4, 0, [0x90, KEY, 90]),
            (STEP * 5, 0, [0x80, KEY, 0]),
            (STEP * 5, 0, [0xB0, number, 30]),
        ]
    );
}

#[test]
fn a_knob_first_turned_for_one_step_keeps_that_as_its_own_value() {
    let mut sequencer = Sequencer::new(Song::default());
    sequencer.command(Command::EditStep(Some(4)));
    sequencer.command(Command::TurnKnob(0, 100));
    sequencer.command(Command::TurnKnob(0, 90));
    assert_eq!(sequencer.song().tracks[0].knobs[0].value, Some(100));
    assert_eq!(step(&sequencer, 4).locks[0], Some(90));
}

#[test]
fn a_knob_that_was_never_turned_sends_nothing() {
    let events = run(&mut playing(Song::default()), LOOP, &[]);
    assert_eq!(events, []);
}

#[test]
fn clearing_a_knob_removes_its_stored_values_only() {
    let mut sequencer = Sequencer::new(song(&[(0, 4, note(KEY))]));
    sequencer.command(Command::EditStep(Some(4)));
    sequencer.command(Command::TurnKnob(0, 100));
    sequencer.command(Command::TurnKnob(1, 50));
    sequencer.command(Command::ClearKnob(0));
    assert_eq!(step(&sequencer, 4).locks[..2], [None, Some(50)]);
    assert_eq!(step(&sequencer, 4).notes(), [note(KEY)]);
}

#[test]
fn a_learned_controller_works_the_knob() {
    let mut sequencer = Sequencer::new(Song::default());
    sequencer.command(Command::LearnController(Some(6)));
    assert_eq!(sequencer.learning(), Some(6));
    let events = sequencer.process(64, RATE, &[cc(3, 20, 64)]).to_vec();
    assert_eq!(
        events,
        [Event {
            frame: 3,
            track: 0,
            knob: 6,
            bytes: [CONTROL_CHANGE, 20, 64]
        }]
    );
    assert_eq!(sequencer.learning(), None);
    let knob = sequencer.song().tracks[0].knobs[6];
    assert_eq!((knob.controller, knob.value), (20, Some(64)));
}

#[test]
fn a_step_button_adds_the_last_key_and_removes_everything() {
    let mut sequencer = Sequencer::new(Song::default());
    sequencer.command(Command::ToggleStep(3));
    assert_eq!(step(&sequencer, 3).notes()[0].key, DEFAULT_KEY);
    run(&mut sequencer, 64, &[on(0, KEY), off(1, KEY)]);
    sequencer.command(Command::ToggleStep(5));
    assert_eq!(step(&sequencer, 5).notes()[0].key, KEY);
    sequencer.command(Command::EditStep(Some(5)));
    sequencer.command(Command::TurnKnob(0, 1));
    sequencer.command(Command::ToggleStep(5));
    assert!(step(&sequencer, 5).is_empty());
}

#[test]
fn the_edited_step_can_change_velocity_and_length() {
    let mut sequencer = Sequencer::new(song(&[(0, 4, note(KEY)), (0, 5, note(KEY))]));
    sequencer.command(Command::SetStepVelocity(5));
    sequencer.command(Command::EditStep(Some(4)));
    sequencer.command(Command::SetStepVelocity(12));
    sequencer.command(Command::SetStepTicks(200));
    let edited = step(&sequencer, 4).notes()[0];
    assert_eq!((edited.velocity, edited.ticks), (12, 200));
    assert_eq!(step(&sequencer, 5).notes(), [note(KEY)]);
}

#[test]
fn clearing_a_track_or_pattern_can_be_undone() {
    let full = song(&[(0, 4, note(KEY)), (1, 4, note(KEY))]);
    let mut sequencer = Sequencer::new(full.clone());
    sequencer.command(Command::ClearTrack);
    assert!(step(&sequencer, 4).is_empty());
    assert!(!sequencer.song().patterns[0].is_empty());
    sequencer.command(Command::Undo);
    sequencer.command(Command::ClearPattern);
    assert!(sequencer.song().patterns[0].is_empty());
    sequencer.command(Command::Undo);
    assert_eq!(*sequencer.song(), full);
}

#[test]
fn the_metronome_marks_beats_and_bars() {
    let mut sequencer = playing(Song::default());
    sequencer.command(Command::SetClick(true));
    let events = run(&mut sequencer, LOOP + 1, &[]);
    let beat = STEP * 4;
    let expected: Vec<_> = (0..5)
        .map(|n| (n * beat, CLICK_TRACK, [u8::from(n % 4 == 0), 0, 0]))
        .collect();
    assert_eq!(events, expected);
}

#[test]
fn stopping_a_live_recording_turns_record_off() {
    let mut sequencer = recording(Song::default());
    assert_eq!(sequencer.editing(), None);
    sequencer.command(Command::Stop);
    assert!(!sequencer.is_recording());
    sequencer.command(Command::ToggleRecord);
    sequencer.command(Command::Play);
    assert!(sequencer.is_recording() && sequencer.editing().is_none());
}

#[test]
fn commands_out_of_range_change_nothing_or_are_limited() {
    let mut sequencer = Sequencer::new(Song::default());
    for command in [
        Command::SelectTrack(TRACKS),
        Command::SelectPattern(PATTERNS),
        Command::ToggleStep(MAX_STEPS),
        Command::EditStep(Some(MAX_STEPS)),
        Command::ToggleMute(TRACKS),
        Command::SetTempo(f64::NAN),
        Command::SetSwing(f64::NAN),
        Command::SetChannel(0, CHANNELS),
        Command::SetVolume(0, f32::NAN),
        Command::SetController(0, 128),
        Command::LearnController(Some(KNOBS)),
        Command::TurnKnob(KNOBS, 0),
        Command::ClearKnob(KNOBS),
        Command::Rest,
    ] {
        sequencer.command(command);
        assert_eq!(*sequencer.song(), Song::default(), "{command:?}");
    }
    sequencer.command(Command::SetTempo(1e9));
    sequencer.command(Command::SetVolume(0, 9.0));
    sequencer.command(Command::EditStep(Some(20)));
    assert_eq!(sequencer.song().tempo, MAX_TEMPO);
    assert_eq!(sequencer.song().tracks[0].volume, 1.0);
    assert_eq!(sequencer.editing(), Some(15), "within the track");
    sequencer.command(Command::SetLength(0));
    assert_eq!(sequencer.song().patterns[0].tracks[0].length, 1);
    assert_eq!(sequencer.editing(), Some(0));
}

#[test]
fn a_full_step_keeps_its_notes() {
    let mut step = Step::default();
    for key in 0..=NOTES_PER_STEP as u8 {
        step.put(note(key));
    }
    let keys: Vec<_> = step.notes().iter().map(|n| n.key).collect();
    assert_eq!(keys, (0..NOTES_PER_STEP as u8).collect::<Vec<_>>());
}

#[test]
fn beats_follow_playback() {
    let mut sequencer = playing(Song::default());
    run(&mut sequencer, 12_000, &[]);
    assert!((sequencer.beats() - 0.5).abs() < 1e-9);
}

#[test]
fn a_recording_that_goes_on_in_another_pattern_is_undone_there() {
    let mut song = song(&[(0, 2, note(KEY))]);
    song.patterns[1].tracks[0].steps[3].put(note(50));
    let before = song.clone();
    let mut sequencer = recording(song);
    sequencer.command(Command::SelectPattern(1));
    run(&mut sequencer, LOOP + 1, &[]);
    run(
        &mut sequencer,
        LOOP - 1,
        &[on(STEP * 4, 60), off(STEP * 5, 60)],
    );
    assert_eq!(sequencer.pattern(), 1);
    assert_ne!(sequencer.song().patterns[1], before.patterns[1]);
    sequencer.command(Command::Undo);
    assert_eq!(*sequencer.song(), before);
}

#[test]
fn a_key_ends_the_same_note_of_the_pattern_before_it_sounds() {
    let mut sequencer = playing(song(&[(0, 0, note(KEY))]));
    let events = run(&mut sequencer, STEP * 2, &[on(100, KEY), off(STEP, KEY)]);
    assert_eq!(
        events,
        [
            (0, 0, [0x90, KEY, 90]),
            (100, 0, [0x80, KEY, 0]),
            (100, 0, [0x90, KEY, 77]),
            (STEP, 0, [0x80, KEY, 0]),
        ]
    );
}

#[test]
fn a_learned_controller_leaves_the_knob_that_had_it() {
    let mut sequencer = Sequencer::new(Song::default());
    let [first, .., last] = DEFAULT_CONTROLLERS;
    sequencer.command(Command::LearnController(Some(7)));
    run(&mut sequencer, 1, &[cc(0, first, 99)]);
    let knobs = sequencer.song().tracks[0].knobs;
    assert_eq!((knobs[7].controller, knobs[7].value), (first, Some(99)));
    assert_eq!((knobs[0].controller, knobs[0].value), (last, None));
}

#[test]
fn a_controller_that_a_file_gives_to_two_knobs_works_both() {
    let mut song = Song::default();
    song.tracks[0].knobs[1].controller = song.tracks[0].knobs[0].controller;
    let number = song.tracks[0].knobs[0].controller;
    let mut sequencer = Sequencer::new(song);
    run(&mut sequencer, 1, &[cc(0, number, 50)]);
    let knobs = sequencer.song().tracks[0].knobs;
    assert_eq!((knobs[0].value, knobs[1].value), (Some(50), Some(50)));
}

#[test]
fn a_held_key_ends_on_the_channel_it_started_on() {
    let mut sequencer = Sequencer::new(Song::default());
    run(&mut sequencer, 1, &[on(0, KEY)]);
    sequencer.command(Command::SetChannel(0, 5));
    let events = run(&mut sequencer, 1, &[off(0, KEY)]);
    assert_eq!(events, [(0, 0, [0x80, KEY, 0])]);
}

#[test]
fn a_pedal_and_a_bend_are_released_where_they_were_pressed() {
    let bend = |low, high| MidiInput {
        frame: 0,
        bytes: [PITCH_BEND, low, high],
    };
    let mut sequencer = Sequencer::new(Song::default());
    run(&mut sequencer, 1, &[cc(0, SUSTAIN, 127), bend(0, 100)]);
    sequencer.command(Command::SelectTrack(2));
    assert_eq!(
        run(&mut sequencer, 1, &[cc(0, SUSTAIN, 0), bend(5, 90)]),
        [
            (0, 0, [0xB0, SUSTAIN, 0]),
            (0, 0, [0xE0, 0, 64]),
            (0, 2, [0xE2, 5, 90]),
        ]
    );
    assert_eq!(
        run(&mut sequencer, 1, &[cc(0, SUSTAIN, 0), bend(0, 64)]),
        [(0, 2, [0xB2, SUSTAIN, 0]), (0, 2, [0xE2, 0, 64])]
    );
}

#[test]
fn a_pattern_that_ends_does_not_start_its_early_first_step_again() {
    let early = Note {
        nudge: -20,
        ..note(KEY)
    };
    let mut song = song(&[(0, 0, early)]);
    song.patterns[1].tracks[0].steps[0].put(note(60));
    let mut sequencer = playing(song);
    run(&mut sequencer, STEP * 2, &[]);
    sequencer.command(Command::SelectPattern(1));
    let events = run(&mut sequencer, LOOP, &[]);
    assert_eq!(starts(&events, 0), [(LOOP - STEP * 2, 60)]);
}

// ---- The arrangement ----

/// Pattern 0 starts with `KEY` and pattern 3 with key 60, which lasts two loops.
fn arranged(sections: &[(u8, u8)]) -> Song {
    let mut song = song(&[(0, 0, note(KEY))]);
    song.patterns[3].tracks[0].steps[0].put(Note {
        ticks: (LOOP_TICKS * 2) as u16,
        ..note(60)
    });
    song.arrangement = sections
        .iter()
        .map(|(pattern, repeats)| Section {
            pattern: *pattern,
            repeats: *repeats,
        })
        .collect();
    song
}
const LOOP_TICKS: i64 = TICKS_PER_STEP * STEPS_PER_PAGE as i64;

fn following(song: Song) -> Sequencer {
    let mut sequencer = Sequencer::new(song);
    sequencer.command(Command::FollowArrangement(true));
    sequencer.command(Command::Play);
    sequencer
}

#[test]
fn sections_play_in_order_and_playing_stops_after_the_last() {
    for block in [1, 480, LOOP * 5] {
        let mut sequencer = following(arranged(&[(0, 2), (3, 1)]));
        assert_eq!(sequencer.section(), Some(0));
        let events = run_in_blocks(&mut sequencer, LOOP * 5, block, &[]);
        assert_eq!(
            events,
            [
                (0, 0, [0x90, KEY, 90]),
                (STEP, 0, [0x80, KEY, 0]),
                (LOOP, 0, [0x90, KEY, 90]),
                (LOOP + STEP, 0, [0x80, KEY, 0]),
                (LOOP * 2, 0, [0x90, 60, 90]),
                (LOOP * 3, 0, [0x80, 60, 0]),
            ],
            "in blocks of {block}"
        );
        assert!(!sequencer.is_playing());
        assert_eq!((sequencer.section(), sequencer.pattern()), (None, 3));
        assert!(sequencer.is_following(), "ready to play it again");
    }
}

#[test]
fn the_playing_section_is_known() {
    let mut sequencer = following(arranged(&[(0, 2), (3, 1)]));
    run(&mut sequencer, LOOP + STEP, &[]);
    assert_eq!((sequencer.section(), sequencer.pattern()), (Some(0), 0));
    run(&mut sequencer, LOOP, &[]);
    assert_eq!((sequencer.section(), sequencer.pattern()), (Some(1), 3));
}

#[test]
fn a_chosen_pattern_takes_over_from_the_arrangement() {
    let mut song = arranged(&[(0, 1), (3, 1)]);
    song.patterns[5].tracks[0].steps[0].put(note(72));
    let mut sequencer = following(song);
    run(&mut sequencer, STEP * 4, &[]);
    sequencer.command(Command::SelectPattern(5));
    assert!(!sequencer.is_following());
    let events = run(&mut sequencer, LOOP * 3, &[]);
    assert_eq!(
        starts(&events, 0),
        [(STEP * 12, 72), (STEP * 28, 72), (STEP * 44, 72)],
        "it starts at the end of the loop, and loops"
    );
    assert!(sequencer.is_playing());
}

#[test]
fn choosing_the_playing_pattern_loops_it() {
    let mut sequencer = following(arranged(&[(0, 1), (3, 1)]));
    sequencer.command(Command::SelectPattern(0));
    let events = run(&mut sequencer, LOOP * 3, &[]);
    assert_eq!(starts(&events, 0), [(0, KEY), (LOOP, KEY), (LOOP * 2, KEY)]);
    assert_eq!(
        (sequencer.is_following(), sequencer.section()),
        (false, None)
    );
}

#[test]
fn an_arrangement_turned_on_while_playing_starts_when_the_loop_ends() {
    let mut song = arranged(&[(3, 1)]);
    song.patterns[5].tracks[0].steps[4].put(note(72));
    let mut sequencer = Sequencer::open(
        song,
        Place {
            pattern: 5,
            ..Place::default()
        },
    );
    sequencer.command(Command::Play);
    run(&mut sequencer, STEP, &[]);
    sequencer.command(Command::FollowArrangement(true));
    assert_eq!(sequencer.section(), None);
    let events = run(&mut sequencer, LOOP * 3, &[]);
    assert_eq!(starts(&events, 0), [(STEP * 3, 72), (STEP * 15, 60)]);
    assert!(!sequencer.is_playing(), "its one section has played");
}

#[test]
fn an_empty_arrangement_loops_the_selected_pattern() {
    let mut sequencer = following(arranged(&[]));
    let events = run(&mut sequencer, LOOP * 2 + 1, &[]);
    assert_eq!(starts(&events, 0), [(0, KEY), (LOOP, KEY), (LOOP * 2, KEY)]);
    assert!(sequencer.is_playing());
}

#[test]
fn play_starts_the_arrangement_again_and_turning_it_off_loops() {
    let mut sequencer = following(arranged(&[(0, 1), (3, 1)]));
    run(&mut sequencer, LOOP + STEP, &[]);
    sequencer.command(Command::Play);
    assert_eq!((sequencer.section(), sequencer.pattern()), (Some(0), 0));
    sequencer.command(Command::FollowArrangement(false));
    assert_eq!(sequencer.section(), None);
    let events = run(&mut sequencer, LOOP * 2 + 1, &[]);
    assert_eq!(
        starts(&events, 0),
        [(0, KEY), (LOOP, KEY), (LOOP * 2, KEY)],
        "after the end of the note that Play cut short"
    );
}

#[test]
fn a_section_that_repeats_keeps_its_early_first_step() {
    let mut song = Song::default();
    song.patterns[0].tracks[0].steps[0].put(Note {
        nudge: -10,
        ..note(KEY)
    });
    song.patterns[3].tracks[0].steps[0].put(note(60));
    song.arrangement = vec![
        Section {
            pattern: 0,
            repeats: 2,
        },
        Section {
            pattern: 0,
            repeats: 1,
        },
        Section {
            pattern: 3,
            repeats: 1,
        },
    ];
    let mut sequencer = following(song);
    let early = STEP * 10 / TICKS_PER_STEP as u32;
    let events = run(&mut sequencer, LOOP * 4, &[]);
    assert_eq!(
        starts(&events, 0),
        [
            (0, KEY),
            (LOOP - early, KEY),
            (LOOP * 2 - early, KEY),
            (LOOP * 3, 60)
        ],
        "early into its second play and into the next section of the same pattern, but not into pattern 3"
    );
}

#[test]
fn sections_are_added_for_the_selected_pattern_and_cleared() {
    let mut sequencer = Sequencer::new(Song::default());
    let room = sequencer.song().arrangement.as_ptr();
    let add = |sequencer: &mut Sequencer, pattern| {
        sequencer.command(Command::SelectPattern(pattern));
        sequencer.command(Command::AddSection);
    };
    add(&mut sequencer, 1);
    sequencer.command(Command::AddSection);
    add(&mut sequencer, 4);
    add(&mut sequencer, 1);
    let sections = |sequencer: &Sequencer| -> Vec<(u8, u8)> {
        let sections = sequencer.song().arrangement.iter();
        sections
            .map(|section| (section.pattern, section.repeats))
            .collect()
    };
    assert_eq!(sections(&sequencer), [(1, 2), (4, 1), (1, 1)]);

    for _ in 0..MAX_REPEATS {
        sequencer.command(Command::AddSection);
    }
    assert_eq!(
        sections(&sequencer)[2..],
        [(1, MAX_REPEATS), (1, 1)],
        "a full section is followed by another"
    );
    for pattern in 0..MAX_SECTIONS * 2 {
        add(&mut sequencer, pattern % 2);
    }
    assert_eq!(sequencer.song().arrangement.len(), MAX_SECTIONS);
    assert_eq!(
        sequencer.song().arrangement.as_ptr(),
        room,
        "the room was there from the start, so nothing was allocated"
    );

    sequencer.command(Command::FollowArrangement(true));
    sequencer.command(Command::Play);
    sequencer.command(Command::ClearArrangement);
    assert_eq!(sequencer.song().arrangement, []);
    assert_eq!((sequencer.section(), sequencer.is_playing()), (None, true));
}

#[test]
fn a_song_opens_with_room_for_its_arrangement_and_where_it_was_left() {
    let place = Place {
        following: true,
        ..Place::default()
    };
    let mut sequencer = Sequencer::open(arranged(&[(3, 1)]), place);
    assert!(sequencer.is_following() && sequencer.place().following);
    let room = sequencer.song().arrangement.as_ptr();
    for _ in 0..MAX_SECTIONS {
        sequencer.command(Command::SelectPattern(
            sequencer.song().arrangement.len() % 2,
        ));
        sequencer.command(Command::AddSection);
    }
    assert_eq!(sequencer.song().arrangement.as_ptr(), room);
}

#[test]
fn a_play_added_to_the_playing_section_is_played() {
    let mut sequencer = following(arranged(&[(0, 1)]));
    run(&mut sequencer, STEP, &[]);
    sequencer.command(Command::AddSection);
    let events = run(&mut sequencer, LOOP * 3, &[]);
    assert_eq!(
        starts(&events, 0),
        [(LOOP - STEP, KEY)],
        "once more, then the end"
    );
    assert!(!sequencer.is_playing());
}

#[test]
fn play_starts_the_arrangement_whatever_pattern_was_waiting() {
    let mut sequencer = playing(arranged(&[(0, 2), (3, 1)]));
    sequencer.command(Command::SelectPattern(6));
    sequencer.command(Command::FollowArrangement(true));
    sequencer.command(Command::Play);
    assert_eq!(sequencer.queued(), None);
    let events = run(&mut sequencer, LOOP * 2 + 1, &[]);
    assert_eq!(starts(&events, 0), [(0, KEY), (LOOP, KEY), (LOOP * 2, 60)]);
}
