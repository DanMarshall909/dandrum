use crate::binding::{Binding, Shaping, Source, Target, When};

fn read(yaml: &str) -> Result<Binding, String> {
    Binding::read(&serde_yaml::from_str(yaml).unwrap())
}

#[test]
fn every_part_is_read() {
    let binding = read(
        "{ from: { control: 74, channel: 2 }, through: [toggle, hold, { curve: 2 }, { range: [200, 8000.5] }],
           to: { track: bass, control: cutoff }, when: bar }",
    );
    let expected = Binding {
        source: Source::Control(74),
        channel: Some(2),
        through: vec![
            Shaping::Toggle,
            Shaping::Hold,
            Shaping::Curve(2.0),
            Shaping::Range(200.0, 8000.5),
        ],
        target: Target::Control {
            track: "bass".into(),
            control: "cutoff".into(),
        },
        when: When::Bar,
    };
    assert_eq!(binding.as_ref(), Ok(&expected));
}

#[test]
fn sources_targets_and_times_are_read_as_written() {
    let source = |from: &str| {
        read(&format!("{{ from: {from}, to: tempo }}"))
            .unwrap()
            .source
    };
    assert_eq!(source("{ note: 36 }"), Source::Note(36));
    assert_eq!(source("{ keys: [36, 51] }"), Source::Keys(36, 51));

    let target = |to: &str| {
        read(&format!("{{ from: {{ note: 1 }}, to: {to} }}"))
            .unwrap()
            .target
    };
    assert_eq!(
        target("{ track: kit, note: 38 }"),
        Target::Note {
            track: "kit".into(),
            note: 38
        }
    );
    assert_eq!(
        target("{ level: bass }"),
        Target::Level {
            track: "bass".into()
        }
    );
    assert_eq!(
        target("{ mute: bass }"),
        Target::Mute {
            track: "bass".into()
        }
    );
    assert_eq!(
        target("{ value: scene }"),
        Target::Value {
            name: "scene".into()
        }
    );
    assert_eq!(
        [target("play"), target("stop"), target("tempo")],
        [Target::Play, Target::Stop, Target::Tempo]
    );

    let when = |when: &str| {
        read(&format!("{{ from: {{ note: 1 }}, to: stop{when} }}"))
            .unwrap()
            .when
    };
    assert_eq!(
        [when(""), when(", when: now"), when(", when: beat")],
        [When::Now, When::Now, When::Beat]
    );
    let script =
        read("{ from: { control: 1 }, through: { script: shapes/square.rhai }, to: { value: a } }")
            .unwrap();
    assert_eq!(
        script.through,
        [Shaping::Script("shapes/square.rhai".into())]
    );
    let one = read("{ from: { control: 1 }, through: { steps: 4 }, to: { value: a } }").unwrap();
    assert_eq!(
        one.through,
        [Shaping::Steps(4)],
        "one shaping needs no list"
    );
}

#[test]
fn a_target_knows_its_track() {
    let track = |to: &str| {
        let binding = read(&format!("{{ from: {{ note: 1 }}, to: {to} }}")).unwrap();
        binding.target.track().map(str::to_owned)
    };
    for to in [
        "{ track: bass, control: a }",
        "{ track: bass, note: 1 }",
        "{ level: bass }",
        "{ mute: bass }",
    ] {
        assert_eq!(track(to).as_deref(), Some("bass"), "{to}");
    }
    assert_eq!(track("play"), None);
}

#[test]
fn a_part_there_is_not_is_refused_with_those_there_are() {
    for (yaml, parts) in [
        ("3", &["is 3", "from: …, to: …"][..]),
        (
            "{ form: 1 }",
            &["the key \"form\"", "from, through, to, when"],
        ),
        (
            "{ to: play }",
            &["has no from", "{ control: 74 }", "{ keys: [36, 51] }"],
        ),
        (
            "{ from: { note: 1 } }",
            &["has no to", "{ mute: bass }", "tempo"],
        ),
        (
            "{ from: { knob: 1 }, to: play }",
            &["{\"knob\":1}", "{ control: 74 }"],
        ),
        (
            "{ from: { control: 128 }, to: play }",
            &["128", "{ control: 74 }"],
        ),
        (
            "{ from: { note: 1, control: 2 }, to: play }",
            &["{ note: 36 }"],
        ),
        (
            "{ from: { keys: [51, 36] }, to: tempo }",
            &["[51,36]", "{ keys: [36, 51] }"],
        ),
        ("{ from: { keys: [51] }, to: tempo }", &["[51]"]),
        ("{ from: pad, to: play }", &["\"pad\""]),
        (
            "{ from: { note: 1, channel: 17 }, to: play }",
            &["channel 17", "1 to 16"],
        ),
        (
            "{ from: { note: 1 }, through: [wobble], to: play }",
            &["\"wobble\"", "toggle, hold, { curve: 2 }", "{ steps: 4 }"],
        ),
        (
            "{ from: { note: 1 }, through: { curve: 0 }, to: tempo }",
            &["{\"curve\":0}"],
        ),
        (
            "{ from: { note: 1 }, through: { range: 3 }, to: tempo }",
            &["{\"range\":3}"],
        ),
        (
            "{ from: { note: 1 }, through: { steps: 1 }, to: tempo }",
            &["{\"steps\":1}"],
        ),
        (
            "{ from: { note: 1 }, through: { wobble: 1 }, to: tempo }",
            &["{\"wobble\":1}"],
        ),
        (
            "{ from: { note: 1 }, to: pause }",
            &["\"pause\"", "play, stop and tempo"],
        ),
        (
            "{ from: { note: 1 }, to: { track: bass } }",
            &["{\"track\":\"bass\"}", "{ level: bass }"],
        ),
        (
            "{ from: { note: 1 }, to: { track: bass, pan: 1 } }",
            &["pan"],
        ),
        (
            "{ from: { note: 1 }, to: { kit: bass, note: 1 } }",
            &["kit"],
        ),
        (
            "{ from: { note: 1 }, to: { track: '', note: 1 } }",
            &["\"\""],
        ),
        (
            "{ from: { note: 1 }, to: { track: bass, control: 3 } }",
            &["\"control\":3"],
        ),
        (
            "{ from: { note: 1 }, to: { track: bass, note: 200 } }",
            &["200"],
        ),
        (
            "{ from: { note: 1 }, to: play, when: later }",
            &["\"later\"", "now, beat and bar"],
        ),
    ] {
        let reason = read(yaml).unwrap_err();
        for part in parts {
            assert!(reason.contains(part), "{yaml}: {reason}");
        }
    }
}

#[test]
fn parts_that_cannot_be_joined_are_refused_with_what_can() {
    for (yaml, part) in [
        (
            "{ from: { control: 1 }, to: { track: a, note: 1 } }",
            "played from { note: … }",
        ),
        (
            "{ from: { note: 1 }, to: { track: a, note: 1 }, when: bar }",
            "leave out when",
        ),
        (
            "{ from: { note: 1 }, through: { steps: 3 }, to: { track: a, note: 1 } }",
            "only on or off",
        ),
        (
            "{ from: { note: 1 }, through: { range: [0, 1] }, to: { mute: a } }",
            "only on or off",
        ),
        (
            "{ from: { keys: [1, 2] }, through: toggle, to: { track: a, note: 1 } }",
            "as hard as it is hit",
        ),
        (
            "{ from: { keys: [1, 2] }, to: { mute: a } }",
            "Use one { note: … }",
        ),
        (
            "{ from: { control: 1 }, through: [{ steps: 3 }, { curve: 2 }], to: tempo }",
            "come last",
        ),
    ] {
        let reason = read(yaml).unwrap_err();
        assert!(reason.contains(part), "{yaml}: {reason}");
    }
}

#[test]
fn what_json_cannot_show_is_still_refused() {
    let reason = read("{ from: { [1, 2]: 3 }, to: play }").unwrap_err();
    assert!(reason.contains("no plain value"), "{reason}");
}
