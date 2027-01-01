use super::*;

fn plugin() -> Plugin {
    Plugin {
        name: "Dandrum Patch Player".into(),
        format: "VST3".into(),
        file: "/plugins/Dandrum Patch Player.vst3".into(),
        id: "1a2b".into(),
        bypassed: false,
        state: Some("song.plugins/track-2-plugin-1.state".into()),
    }
}

fn full_project() -> Project {
    let mut project = Project {
        place: Place {
            track: TRACKS - 1,
            pattern: PATTERNS - 1,
            click: true,
            following: true,
        },
        ..Project::default()
    };
    let song = &mut project.song;
    song.tempo = 97.5;
    song.swing = 62.0;
    song.quantise = false;
    song.arrangement = vec![
        Section {
            pattern: 4,
            repeats: 1,
        },
        Section {
            pattern: PATTERNS as u8 - 1,
            repeats: MAX_REPEATS,
        },
    ];
    song.tracks[1].channel = 9;
    song.tracks[1].volume = 0.8;
    song.tracks[1].muted = true;
    song.tracks[1].knobs[2] = Knob {
        controller: 20,
        value: Some(5),
    };
    song.tracks[1].knobs[3].value = Some(0);
    let track = &mut song.patterns[4].tracks[1];
    track.length = 64;
    track.steps[63].locks[7] = Some(127);
    for (key, nudge) in (MIN_NUDGE..=MAX_NUDGE).enumerate() {
        track.steps[key / NOTES_PER_STEP].put(Note {
            key: key as u8,
            velocity: 1,
            nudge,
            ticks: key as u16 * 64 + 1,
        });
    }
    project.chains[1] = Chain {
        plugins: vec![
            plugin(),
            Plugin {
                bypassed: true,
                state: None,
                ..plugin()
            },
        ],
        assignments: vec![Assignment {
            knob: 1,
            plugin: 2,
            parameter: "cutoff".into(),
        }],
    };
    project
}

#[test]
fn a_saved_project_opens_the_same() {
    let project = full_project();
    let yaml = project.to_yaml();
    assert_eq!(Project::from_yaml(&yaml), Ok(project), "{yaml}");
}

#[test]
fn a_new_project_is_four_lines() {
    let yaml = Project::default().to_yaml();
    assert_eq!(
        yaml,
        "groovebox: 1\ntempo: 120.0\nswing: 50.0\nquantise: true\n"
    );
    assert_eq!(Project::from_yaml(&yaml), Ok(Project::default()));
}

#[test]
fn a_file_lists_only_what_is_used() {
    let mut project = Project::default();
    project.song.tracks[0].volume = 0.8;
    let step = &mut project.song.patterns[0].tracks[0].steps[4];
    step.put(Note {
        key: 36,
        velocity: 100,
        nudge: 0,
        ticks: TICKS_PER_STEP as u16,
    });
    step.locks[0] = Some(90);
    assert_eq!(
        project.to_yaml(),
        "groovebox: 1
tempo: 120.0
swing: 50.0
quantise: true
tracks:
- track: 1
  channel: 1
  volume: 0.8
patterns:
- pattern: 1
  tracks:
  - track: 1
    length: 16
    steps:
    - step: 5
      notes:
      - note: 36
        velocity: 100
      knobs:
        1: 90
"
    );
}

#[test]
fn a_file_written_by_hand_needs_only_a_version_and_a_note() {
    let yaml = "
groovebox: 1
patterns:
  - pattern: 2
    tracks:
      - track: 1
        steps: [{ step: 1, notes: [{ note: 36 }] }]
";
    let mut expected = Project::default();
    expected.song.patterns[1].tracks[0].steps[0].put(Note {
        key: 36,
        velocity: DEFAULT_VELOCITY,
        nudge: 0,
        ticks: TICKS_PER_STEP as u16,
    });
    assert_eq!(Project::from_yaml(yaml), Ok(expected));
}

#[test]
fn a_mistake_is_refused_with_a_message_that_names_it() {
    let step = |step: &str| {
        format!(
            "groovebox: 1\npatterns: [{{ pattern: 1, tracks: [{{ track: 2, steps: [{step}] }}] }}]"
        )
    };
    let track = |track: &str| format!("groovebox: 1\ntracks: [{track}]");
    let many = |item: &str, count: usize| vec![item; count].join(", ");
    let plugin = "{ name: a, format: CLAP, file: a, id: a }";
    let cases = [
        ("tempo: 120".into(), "missing field `groovebox`"),
        (
            "groovebox: 2".into(),
            "groovebox is 2, but this app reads version 1",
        ),
        (
            "groovebox: 1\ntempo: 500".into(),
            "tempo is 500, but must be 20 to 300",
        ),
        ("groovebox: 1\ntempo: .nan".into(), "tempo is NaN"),
        (
            "groovebox: 1\nswing: 80".into(),
            "swing is 80, but must be 50 to 75",
        ),
        ("groovebox: 1\ntemp: 90".into(), "unknown field `temp`"),
        (track("{ track: 9 }"), "track is 9, but must be 1 to 8"),
        (track("{ track: 0 }"), "track is 0"),
        (
            track("{ track: 1 }, { track: 1 }"),
            "track 1 is given twice",
        ),
        (track("{ track: 3, channel: 17 }"), "track 3: channel is 17"),
        (track("{ track: 3, channel: 0 }"), "track 3: channel is 0"),
        (track("{ track: 3, volume: 2 }"), "track 3: volume is 2"),
        (track("{ track: 3, knobs: [{ knob: 9 }] }"), "knob is 9"),
        (
            track("{ track: 3, knobs: [{ knob: 1, cc: 128 }] }"),
            "track 3, knob 1: cc is 128",
        ),
        (
            track("{ track: 3, knobs: [{ knob: 1, value: 128 }] }"),
            "knob 1: value is 128",
        ),
        (
            track(&format!("{{ track: 1, plugins: [{}] }}", many(plugin, 9))),
            "the number of plugins is 9",
        ),
        (
            track("{ track: 1, assignments: [{ knob: 2, plugin: 1, parameter: a }] }"),
            "knob 2 is assigned to plugin 1, which the track does not have",
        ),
        (
            "groovebox: 1\npatterns: [{ pattern: 17, tracks: [] }]".into(),
            "pattern is 17",
        ),
        (
            "groovebox: 1\npatterns: [{ pattern: 1, tracks: [{ track: 2, length: 65 }] }]".into(),
            "pattern 1, track 2: length is 65",
        ),
        (step("{ step: 65 }"), "pattern 1, track 2: step is 65"),
        (step("{ step: 1 }, { step: 1 }"), "step 1 is given twice"),
        (
            step("{ step: 5, notes: [{ note: 128 }] }"),
            "pattern 1, track 2, step 5: note is 128",
        ),
        (
            step("{ step: 5, notes: [{ note: 1, velocity: 0 }] }"),
            "velocity is 0",
        ),
        (
            step("{ step: 5, notes: [{ note: 1, length: 0 }] }"),
            "length is 0",
        ),
        (
            step("{ step: 5, notes: [{ note: 1, late: 0.6 }] }"),
            "late is 0.6",
        ),
        (
            step(&format!(
                "{{ step: 5, notes: [{}] }}",
                many("{ note: 1 }", 9)
            )),
            "the number of notes is 9",
        ),
        (step("{ step: 5, knobs: { 9: 1 } }"), "knob is 9"),
        (step("{ step: 5, knobs: { 1: 128 } }"), "knob value is 128"),
    ];
    for (yaml, message) in cases {
        let error = Project::from_yaml(&yaml).expect_err(&yaml);
        assert!(error.contains(message), "{yaml}\ngave: {error}");
    }
}

#[test]
fn a_selection_out_of_range_is_refused() {
    for (yaml, name) in [
        ("groovebox: 1\nselected_track: 9\n", "selected_track is 9"),
        (
            "groovebox: 1\nselected_pattern: 0\n",
            "selected_pattern is 0",
        ),
    ] {
        let error = Project::from_yaml(yaml).expect_err("it is out of range");
        assert!(error.contains(name), "{error}");
    }
}

#[test]
fn an_arrangement_is_written_as_patterns_and_plays() {
    let yaml = full_project().to_yaml();
    assert!(
        yaml.contains(
            "play_arrangement: true\narrangement:\n- pattern: 5\n- pattern: 16\n  repeats: 64\n"
        ),
        "{yaml}"
    );
    let by_hand = "groovebox: 1\narrangement: [{ pattern: 2, repeats: 3 }, { pattern: 1 }]";
    let project = Project::from_yaml(by_hand).expect("it is a valid file");
    let sections = project.song.arrangement.iter();
    assert_eq!(
        sections
            .map(|section| (section.pattern, section.repeats))
            .collect::<Vec<_>>(),
        [(1, 3), (0, 1)]
    );
    assert!(!project.place.following, "off unless the file turns it on");
}

#[test]
fn a_mistake_in_the_arrangement_is_refused_with_its_section() {
    let many = vec!["{ pattern: 1 }"; MAX_SECTIONS + 1].join(", ");
    for (arrangement, message) in [
        (
            "{ pattern: 1 }, { pattern: 17 }",
            "section 2: pattern is 17, but must be 1 to 16",
        ),
        (
            "{ pattern: 3, repeats: 0 }",
            "section 1: repeats is 0, but must be 1 to 64",
        ),
        (
            "{ pattern: 3, repeats: 65 }",
            "section 1: repeats is 65, but must be 1 to 64",
        ),
        (
            "{ pattern: 3, repeats: 300 }",
            "section 1: repeats is 300, but must be 1 to 64",
        ),
        ("{ pattern: 3, times: 2 }", "unknown field `times`"),
        (
            many.as_str(),
            "arrangement length is 65, but must be 0 to 64",
        ),
    ] {
        let yaml = format!("groovebox: 1\narrangement: [{arrangement}]");
        let error = Project::from_yaml(&yaml).expect_err("it has a mistake");
        assert!(error.contains(message), "{error}");
    }
}
