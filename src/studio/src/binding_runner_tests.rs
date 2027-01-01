use crate::binding::{Binding, Target};
use crate::binding_runner::{
    Action, ActionKind, Block, CAPACITY, Midi, Place, Runner, Standing, runner,
};

/// What the host does, with scripts that square, fail and always give 1.
trait Play {
    fn play(&mut self, midi: &mut [Midi], block: Block) -> &[Action];
}
impl Play for Runner {
    fn play(&mut self, midi: &mut [Midi], block: Block) -> &[Action] {
        self.render(midi, block, |script, value| match script {
            0 => Some(value * value),
            1 => None,
            _ => Some(5.0),
        })
    }
}

const FRAMES: u32 = 1000;
/// A beat is ten blocks.
const PER_FRAME: f64 = 1.0e-4;
const STILL: Block = Block {
    frames: FRAMES,
    beat: 0.0,
    beats_per_frame: 0.0,
};

fn at(beat: f64) -> Block {
    Block {
        frames: FRAMES,
        beat,
        beats_per_frame: PER_FRAME,
    }
}

fn read(yaml: &str) -> Binding {
    Binding::read(&serde_yaml::from_str(yaml).unwrap()).unwrap()
}

/// On track 3: a control or a named value numbered 7, from 100 to 300.
fn place(binding: &Binding) -> Place {
    let (minimum, maximum) = match binding.target {
        Target::Control { .. } => (100.0, 300.0),
        Target::Tempo => (20.0, 300.0),
        _ => (0.0, 1.0),
    };
    let number = if let Target::Note { note, .. } = binding.target {
        note.into()
    } else {
        7
    };
    Place {
        track: 3,
        number,
        minimum,
        maximum,
    }
}

fn make_after(yaml: &[&str], old: Option<&Standing>) -> (Standing, Runner) {
    let bindings: Vec<_> = yaml.iter().map(|yaml| read(yaml)).collect();
    let places: Vec<_> = bindings.iter().map(place).collect();
    runner(bindings, &places, old)
}

fn make(yaml: &str) -> Runner {
    make_after(&[yaml], None).1
}

fn midi(frame: u32, bytes: [u8; 3]) -> Midi {
    Midi {
        frame,
        bytes,
        is_bound: false,
    }
}
fn knob(value: u8) -> Midi {
    midi(10, [0xb0, 74, value])
}
fn hit(velocity: u8) -> Midi {
    midi(10, [0x90, 36, velocity])
}
fn let_go() -> Midi {
    midi(20, [0x80, 36, 64])
}

/// The values of what happens, each message in a block of its own while the transport stands still.
fn values(yaml: &str, messages: &[Midi]) -> Vec<f32> {
    let mut runner = make(yaml);
    let mut values = Vec::new();
    for message in messages {
        values.extend(
            runner
                .play(&mut [*message], STILL)
                .iter()
                .map(|action| action.value),
        );
    }
    values
}

#[test]
fn a_knob_moves_a_control_over_its_range_on_its_frame() {
    let mut runner = make("{ from: { control: 74 }, to: { track: bass, control: cutoff } }");
    let mut messages = [knob(0), midi(500, [0xb5, 74, 127])];
    let moved = |frame, value| Action {
        frame,
        kind: ActionKind::Control,
        track: 3,
        number: 7,
        value,
    };
    assert_eq!(
        runner.play(&mut messages, STILL),
        [moved(10, 100.0), moved(500, 300.0)]
    );
    assert!(messages.iter().all(|message| message.is_bound));
    assert_eq!(runner.play(&mut [], STILL), []);
}

#[test]
fn a_message_of_another_source_is_left_alone() {
    let mut runner = make("{ from: { control: 74, channel: 2 }, to: { level: bass } }");
    let mut messages = [
        midi(0, [0xb0, 74, 1]),
        midi(0, [0xb1, 73, 1]),
        midi(0, [0x91, 74, 1]),
        midi(0, [0xe1, 74, 1]),
    ];
    assert_eq!(runner.play(&mut messages, STILL), []);
    assert!(messages.iter().all(|message| !message.is_bound));
    assert_eq!(
        runner.play(&mut [midi(0, [0xb1, 74, 127])], STILL)[0].value,
        1.0
    );
}

#[test]
fn a_pad_plays_a_note_as_hard_as_it_is_hit() {
    let mut runner = make("{ from: { note: 36 }, to: { track: kit, note: 40 } }");
    let played = runner.play(&mut [hit(127), let_go()], STILL).to_vec();
    assert_eq!(
        played
            .iter()
            .map(|note| (note.kind, note.number, note.frame))
            .collect::<Vec<_>>(),
        [
            (ActionKind::NoteStart, 40, 10),
            (ActionKind::NoteEnd, 40, 20)
        ]
    );
    assert_eq!(played[0].value, 1.0);
    let soft = runner.play(&mut [hit(32)], STILL)[0].value;
    assert!((soft - 32.0 / 127.0).abs() < 1.0e-6);
    assert_eq!(
        runner.play(&mut [hit(0)], STILL)[0].kind,
        ActionKind::NoteEnd,
        "a velocity of 0 is an end"
    );
}

#[test]
fn a_range_of_keys_plays_from_a_note_up() {
    let mut runner = make("{ from: { keys: [36, 50] }, to: { track: kit, note: 120 } }");
    let keys = [
        [0x90, 36, 100],
        [0x80, 36, 0],
        [0x90, 43, 100],
        [0x90, 44, 100],
        [0x90, 51, 100],
    ];
    let mut messages = keys.map(|bytes| midi(0, bytes));
    let played: Vec<_> = runner
        .play(&mut messages, STILL)
        .iter()
        .map(|note| (note.kind, note.number))
        .collect();
    assert_eq!(
        played,
        [
            (ActionKind::NoteStart, 120),
            (ActionKind::NoteEnd, 120),
            (ActionKind::NoteStart, 127)
        ],
        "and nothing above the highest"
    );
    assert!(!messages[4].is_bound);
}

#[test]
fn a_range_of_keys_picks_a_value() {
    let yaml = "{ from: { keys: [36, 39] }, through: { steps: 4 }, to: { value: scene } }";
    let key = |key| midi(0, [0x90, key, 1]);
    assert_eq!(
        values(yaml, &[key(36), key(37), let_go(), key(39)]),
        [1.0, 2.0, 4.0],
        "letting go changes nothing"
    );
}

#[test]
fn a_toggle_goes_on_and_off_each_time_it_is_hit() {
    let yaml = "{ from: { note: 36 }, through: toggle, to: { mute: bass } }";
    assert_eq!(
        values(yaml, &[hit(1), let_go(), hit(127), let_go(), hit(9)]),
        [1.0, 0.0, 1.0]
    );
    let knobs = "{ from: { control: 74 }, through: toggle, to: { mute: bass } }";
    assert_eq!(
        values(knobs, &[knob(127), knob(90), knob(0), knob(64)]),
        [1.0, 0.0],
        "a button's control too"
    );
}

#[test]
fn a_pad_is_on_while_it_is_held() {
    let plain = "{ from: { note: 36 }, to: { mute: bass } }";
    assert_eq!(
        values(plain, &[hit(1), let_go()]),
        [1.0, 0.0],
        "however softly it is hit"
    );
    let held = "{ from: { note: 36 }, through: hold, to: { level: bass } }";
    assert_eq!(values(held, &[hit(5), let_go()]), [1.0, 0.0]);
    let muted = "{ from: { note: 36 }, through: hold, to: { mute: bass } }";
    assert_eq!(values(muted, &[hit(5), let_go()]), [1.0, 0.0]);
}

#[test]
fn a_curve_bends_what_lies_between() {
    let yaml = "{ from: { control: 74 }, through: { curve: 2 }, to: { level: bass } }";
    let bent = values(yaml, &[knob(0), knob(64), knob(127)]);
    assert_eq!([bent[0], bent[2]], [0.0, 1.0]);
    assert!((bent[1] - (64.0_f32 / 127.0).powi(2)).abs() < 1.0e-6);
}

#[test]
fn a_range_gives_values_of_the_targets_own() {
    let to = |to: &str| {
        format!("{{ from: {{ control: 74 }}, through: {{ range: [250, 50] }}, to: {to} }}")
    };
    let all = [knob(0), knob(127)];
    assert_eq!(
        values(&to("{ track: bass, control: cutoff }"), &all),
        [250.0, 100.0],
        "within what it takes"
    );
    assert_eq!(values(&to("{ value: depth }"), &all), [250.0, 50.0]);
    assert_eq!(values(&to("tempo"), &all), [250.0, 50.0]);
}

#[test]
fn steps_pick_one_of_a_few() {
    let to = |to: &str| format!("{{ from: {{ control: 74 }}, through: {{ steps: 4 }}, to: {to} }}");
    let quarters = [knob(0), knob(31), knob(32), knob(70), knob(127)];
    assert_eq!(
        values(&to("{ value: scene }"), &quarters),
        [1.0, 1.0, 2.0, 3.0, 4.0]
    );
    let control = values(&to("{ track: bass, control: cutoff }"), &quarters);
    assert_eq!(
        [control[0], control[4]],
        [100.0, 300.0],
        "from the least to the most"
    );
    assert!((control[2] - 500.0 / 3.0).abs() < 1.0e-3);
}

#[test]
fn shapings_make_a_chain() {
    let yaml = "{ from: { note: 36 }, through: [toggle, { range: [120, 90] }], to: tempo }";
    assert_eq!(values(yaml, &[hit(1), let_go(), hit(1)]), [90.0, 120.0]);
    let bent =
        "{ from: { control: 74 }, through: [{ curve: 2 }, { steps: 4 }], to: { value: scene } }";
    assert_eq!(values(bent, &[knob(80), knob(100)]), [2.0, 3.0]);
}

#[test]
fn the_transport_is_triggered_once_for_each_hit() {
    for (to, kind) in [("play", ActionKind::Play), ("stop", ActionKind::Stop)] {
        let mut runner = make(&format!("{{ from: {{ note: 36 }}, to: {to} }}"));
        let happened = runner.play(&mut [hit(3), let_go(), hit(3)], STILL);
        assert_eq!(
            happened
                .iter()
                .map(|action| action.kind)
                .collect::<Vec<_>>(),
            [kind, kind]
        );
    }
    assert_eq!(
        values(
            "{ from: { control: 74 }, to: play }",
            &[knob(64), knob(127), knob(0)]
        ),
        [1.0],
        "a pedal too"
    );
    assert_eq!(
        values(
            "{ from: { note: 36 }, through: toggle, to: stop }",
            &[hit(1), let_go(), hit(1)]
        ),
        [1.0]
    );
}

const MUTE_ON: &str = "{ from: { note: 36 }, through: toggle, to: { mute: bass }, when: ";

/// The beats on which something happens from `start` on, with a hit in the first block.
fn beats_after(when: &str, start: f64, blocks: u32) -> Vec<f64> {
    let mut runner = make(&format!("{MUTE_ON}{when} }}"));
    let mut beats = Vec::new();
    for index in 0..blocks {
        let block = at(start + f64::from(index * FRAMES) * PER_FRAME);
        let mut messages = if index == 0 { vec![hit(1)] } else { vec![] };
        let happened = runner.play(&mut messages, block);
        beats.extend(
            happened
                .iter()
                .map(|action| block.beat + f64::from(action.frame) * PER_FRAME),
        );
    }
    beats
}

#[test]
fn it_waits_for_the_next_beat_or_bar() {
    let near = |beats: Vec<f64>, beat: f64| beats.len() == 1 && (beats[0] - beat).abs() < PER_FRAME;
    assert!(near(beats_after("bar", 1.5, 60), 4.0));
    assert!(near(beats_after("beat", 1.5, 60), 2.0));
    assert!(near(beats_after("now", 1.5, 60), 1.501));
    assert!(
        near(beats_after("beat", 1.95, 60), 2.0),
        "also within the block it is hit in"
    );
    assert!(
        near(beats_after("bar", 3.999, 60), 4.0),
        "and on the frame that the bar starts on"
    );
}

#[test]
fn what_is_hit_last_before_the_bar_counts() {
    let mut runner = make("{ from: { control: 74 }, to: { level: bass }, when: bar }");
    assert_eq!(runner.play(&mut [knob(127)], at(1.0)), []);
    assert_eq!(runner.play(&mut [knob(0)], at(1.1)), []);
    let happened = runner.play(&mut [], at(3.95));
    assert_eq!(
        (happened.len(), happened[0].value, happened[0].frame),
        (1, 0.0, 500)
    );
}

#[test]
fn a_beat_before_a_message_of_the_same_block_comes_first() {
    let mut runner = make("{ from: { control: 74 }, to: { level: bass }, when: beat }");
    runner.play(&mut [knob(127)], at(1.5));
    let happened = runner
        .play(&mut [midi(700, [0xb0, 74, 0])], at(1.95))
        .to_vec();
    assert_eq!(
        happened
            .iter()
            .map(|action| (action.frame, action.value))
            .collect::<Vec<_>>(),
        [(500, 1.0)]
    );
    assert_eq!(runner.play(&mut [], at(2.95))[0].value, 0.0);
}

#[test]
fn nothing_waits_while_the_transport_stands_still() {
    let mut runner = make(&format!("{MUTE_ON}bar }}"));
    assert_eq!(runner.play(&mut [hit(1)], STILL).len(), 1);
    assert_eq!(runner.play(&mut [hit(1), let_go()], at(1.0)).len(), 0);
    assert_eq!(
        runner.play(&mut [], STILL).len(),
        0,
        "the pad was held, so it was not hit again"
    );
    runner.play(&mut [hit(1)], at(1.0));
    assert_eq!(
        runner.play(&mut [], STILL)[0].frame,
        0,
        "what waited happens when it stops"
    );
}

#[test]
fn what_bindings_do_comes_in_order() {
    let to_level = |control| format!("{{ from: {{ control: {control} }}, to: {{ level: bass }} }}");
    let (_, mut runner) = make_after(&[&to_level(74), &to_level(75)], None);
    let mut messages = [
        midi(5, [0xb0, 75, 0]),
        midi(9, [0xb0, 74, 127]),
        midi(9, [0xb0, 75, 127]),
    ];
    let happened = runner.play(&mut messages, STILL);
    assert_eq!(
        happened
            .iter()
            .map(|action| (action.frame, action.value))
            .collect::<Vec<_>>(),
        [(5, 0.0), (9, 1.0), (9, 1.0)]
    );
}

#[test]
fn a_flood_is_cut_off() {
    let mut runner = make("{ from: { control: 74 }, to: { level: bass } }");
    let mut flood = vec![knob(1); CAPACITY + 10];
    assert_eq!(runner.play(&mut flood, STILL).len(), CAPACITY);
}

#[test]
fn a_binding_goes_on_from_where_it_was_when_the_studio_is_saved() {
    let now = format!("{MUTE_ON}now }}");
    let on_the_bar = format!("{MUTE_ON}bar }}");
    let other = "{ from: { note: 36 }, through: toggle, to: { level: bass } }";
    let (standing, mut old) = make_after(&[&now, &on_the_bar], None);
    assert_eq!(
        old.play(&mut [hit(1), let_go()], at(3.8)).len(),
        1,
        "the other waits"
    );
    let (_, mut new) = make_after(&[other, &on_the_bar, &now], Some(&standing));
    let happened = |actions: &[Action]| {
        actions
            .iter()
            .map(|action| (action.kind, action.frame, action.value))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        happened(new.play(&mut [], at(3.95))),
        [(ActionKind::Mute, 500, 1.0)],
        "what waited is not lost"
    );
    let hits = happened(new.play(&mut [hit(1)], STILL));
    assert_eq!(
        hits,
        [
            (ActionKind::Level, 10, 1.0),
            (ActionKind::Mute, 10, 0.0),
            (ActionKind::Mute, 10, 0.0)
        ]
    );
}

const SQUARE: &str = "{ script: shapes/square.rhai }";

#[test]
fn a_script_shapes_a_value_in_its_place_in_the_chain() {
    let through = |chain: &str| {
        let yaml = format!(
            "{{ from: {{ control: 74 }}, through: [{chain}], to: {{ track: bass, control: cutoff }} }}"
        );
        values(&yaml, &[knob(127), knob(0)])
    };
    assert_eq!(through(SQUARE), [300.0, 100.0]);
    assert_eq!(
        through(&format!("{SQUARE}, {SQUARE}, {{ range: [100, 200] }}")),
        [0.0; 0],
        "the second one fails, and nothing moves"
    );
    let yaml = format!(
        "{{ from: {{ control: 74 }}, through: {SQUARE}, to: {{ track: bass, control: cutoff }} }}"
    );
    let half = values(&yaml, &[knob(64)])[0];
    assert!(
        (half - (100.0 + 200.0 * (64.0_f32 / 127.0).powi(2))).abs() < 1e-3,
        "{half}"
    );
}

#[test]
fn the_scripts_of_all_bindings_are_numbered_in_order() {
    let to = |name: &str, from: u8| {
        format!("{{ from: {{ control: {from} }}, through: {SQUARE}, to: {{ value: {name} }} }}")
    };
    let bindings = [to("a", 1), to("b", 74), to("c", 75)];
    let (_, mut runner) = make_after(&bindings.each_ref().map(String::as_str), None);
    let mut played = |control| {
        let actions = runner.play(&mut [midi(0, [0xb0, control, 127])], STILL);
        actions
            .iter()
            .map(|action| action.value)
            .collect::<Vec<_>>()
    };
    assert_eq!(played(1), [1.0]);
    assert_eq!(played(74), [0.0; 0], "the second script fails");
    assert_eq!(played(75), [1.0], "what a script gives ends at 1");
}

#[test]
fn a_script_cannot_keep_a_note_from_ending() {
    let yaml =
        format!("{{ from: {{ note: 36 }}, through: {SQUARE}, to: {{ track: bass, note: 40 }} }}");
    // The third script always gives the most.
    let other = format!("{{ from: {{ control: 1 }}, through: {SQUARE}, to: {{ value: a }} }}");
    let (_, mut runner) = make_after(&[&other, &other, &yaml], None);
    let kinds: Vec<_> = runner
        .play(&mut [hit(10), let_go()], STILL)
        .iter()
        .map(|action| (action.kind, action.value))
        .collect();
    assert_eq!(
        kinds,
        [(ActionKind::NoteStart, 1.0), (ActionKind::NoteEnd, 0.0)]
    );
}

#[test]
fn a_script_decides_whether_something_is_on() {
    let yaml = format!("{{ from: {{ note: 36 }}, through: {SQUARE}, to: {{ mute: bass }} }}");
    assert_eq!(
        values(&yaml, &[hit(127), let_go(), hit(40)]),
        [1.0, 0.0, 0.0]
    );
}

#[test]
fn a_range_of_keys_goes_through_every_shaping() {
    let key = |number| midi(0, [0x90, number, 100]);
    let through = |part: &str, keys: &[Midi]| {
        values(
            &format!(
                "{{ from: {{ keys: [60, 64] }}, through: {part}, to: {{ track: bass, control: cutoff }} }}"
            ),
            keys,
        )
    };
    assert_eq!(through("{ curve: 2 }", &[key(62)]), [150.0]);
    assert_eq!(through(SQUARE, &[key(62)]), [150.0]);
    assert_eq!(through("hold", &[key(60)]), [300.0]);
    assert_eq!(
        through("toggle", &[key(60), key(61), key(60)]),
        [300.0, 100.0, 300.0]
    );
}
