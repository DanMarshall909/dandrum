//! Hosts Dandrum's own CLAP plugins. CTest builds them and gives their path.
use std::path::PathBuf;

use dandrum_groovebox::clap_host::{ClapPlugin, Transport, descriptions};
use dandrum_groovebox::sequencer::MidiInput;

const PLUGIN_FILE: &str = "DANDRUM_CLAP_PLUGIN_PATH";
const SYNTH: &str = "org.dandrum.experimental.tb303";
const GAIN: &str = "org.dandrum.experimental.signed-gain";
const RATE: f64 = 48_000.0;
const FRAMES: usize = 512;

fn file() -> PathBuf {
    std::env::var_os(PLUGIN_FILE)
        .unwrap_or_else(|| panic!("set {PLUGIN_FILE} to DandrumHeadlessProof.clap"))
        .into()
}

fn open(id: &str) -> Box<ClapPlugin> {
    let mut plugin = ClapPlugin::open(&file(), id).expect("the plugin opens");
    plugin.activate(RATE, FRAMES as u32).expect("it activates");
    plugin
}

#[test]
#[ignore = "needs a built CLAP plugin; CTest runs it as groovebox-clap-host"]
fn dandrums_synth_plays_through_dandrums_gain() {
    let found = descriptions(&file()).expect("the file is read");
    let ids: Vec<_> = found
        .iter()
        .map(|d| (d.id.as_str(), d.is_instrument))
        .collect();
    assert_eq!(ids, [(SYNTH, true), (GAIN, false)]);

    let (mut synth, mut gain) = (open(SYNTH), open(GAIN));
    assert_eq!(
        (synth.main_channels(), gain.main_channels()),
        ((0, 2), (2, 2))
    );
    let start = MidiInput {
        frame: 100,
        bytes: [0x90, 48, 110],
    };
    let (mut left, mut right) = ([0.0; FRAMES], [0.0; FRAMES]);
    synth.process(&mut [&mut left, &mut right], &[start], Transport::default());
    assert_eq!(left[..100], [0.0; 100], "silent until the note");
    assert!(left[100..].iter().any(|sample| sample.abs() > 1.0e-6));

    gain.set_value(0, 0.25);
    let (dry, dry_right) = (left, right);
    gain.process(&mut [&mut left, &mut right], &[], Transport::default());
    for (wet, dry) in left.iter().chain(&right).zip(dry.iter().chain(&dry_right)) {
        assert!(
            (wet - dry * 0.25).abs() < 1.0e-6,
            "{wet} is not a quarter of {dry}"
        );
    }

    let state = gain.save_state().expect("it saves");
    gain.set_value(0, 1.0);
    let mut other = open(GAIN);
    assert!(other.load_state(&state));
    assert_eq!(other.value(0), 0.25);
}
