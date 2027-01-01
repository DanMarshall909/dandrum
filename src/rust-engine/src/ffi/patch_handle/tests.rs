use std::ffi::{CStr, CString};

use super::*;
use crate::ffi::{
    DandrumKernelInputBusView, DandrumKernelOutputBusView, NOT_LIVE_MESSAGE,
    dandrum_kernel_destroy, dandrum_kernel_note_on_at, dandrum_kernel_render,
    dandrum_kernel_take_script_problem,
};
use crate::module_library::ModuleLibrarySeedError;

const FRAMES: usize = 64;
const SAMPLE_RATE_HZ: u32 = 48_000;
const EFFECT: &str = "metadata: { name: Level }\nports:\n  - { name: in, direction: input, signal: audio, channels: 2, maps_to: amp.audio_in }\n  - { name: notes, direction: input, signal: event, channels: 1, maps_to: held.events }\n  - { name: level, direction: input, signal: control, channels: 1, default: 0.5, min: 0, max: 2, maps_to: amp.gain }\n  - { name: spare, direction: input, signal: control, channels: 1, default: 3, maps_to: copy.offset }\n  - { name: out, direction: output, signal: audio, channels: 2, maps_from: amp.audio_out }\n  - { name: copied, direction: output, signal: control, channels: 1, maps_from: copy.value }\nmodules:\n  - { id: amp, type: gain, static: { channels: 2 } }\n  - { id: held, type: note_to_control }\n  - { id: copy, type: curve_mapper }\nconnections: []\n";

/// Closes the handle when a test ends.
struct Patch(*mut DandrumPatch);

impl Patch {
    fn open(yaml: &str) -> Self {
        Self::open_in(yaml, c".")
    }

    fn open_in(yaml: &str, directory: &CStr) -> Self {
        let patch = unsafe { dandrum_patch_open(yaml.as_ptr(), yaml.len(), directory.as_ptr()) };
        assert!(!patch.is_null(), "because valid arguments give a handle");
        Self(patch)
    }

    fn error(&self) -> String {
        text(unsafe { dandrum_patch_error(self.0) })
    }

    fn prepare(&self) -> *mut DandrumKernelInstrument {
        unsafe { dandrum_patch_prepare(self.0, SAMPLE_RATE_HZ, FRAMES as u32) }
    }

    fn port(&self, index: usize) -> Option<DandrumPatchPort> {
        let mut port = std::mem::MaybeUninit::uninit();
        unsafe { dandrum_patch_port(self.0, index, port.as_mut_ptr()) }
            .then(|| unsafe { port.assume_init() })
    }
}

impl Drop for Patch {
    fn drop(&mut self) {
        unsafe { dandrum_patch_destroy(self.0) };
    }
}

fn text(view: DandrumKernelStringView) -> String {
    let bytes = unsafe { std::slice::from_raw_parts(view.data.cast::<u8>(), view.size) };
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn patch_handle_lists_every_root_port_with_its_range() {
    let patch = Patch::open(EFFECT);
    assert_eq!(patch.error(), "", "because the patch parses");
    assert_eq!(text(unsafe { dandrum_patch_name(patch.0) }), "Level");
    let ports = (0..unsafe { dandrum_patch_port_count(patch.0) })
        .map(|index| patch.port(index).unwrap())
        .map(|port| {
            (
                text(port.name),
                port.direction,
                port.signal_type,
                port.channel_count,
            )
        })
        .collect::<Vec<_>>();
    let expected = [
        ("in", DIRECTION_INPUT, SIGNAL_AUDIO, 2),
        ("notes", DIRECTION_INPUT, SIGNAL_EVENT, 1),
        ("level", DIRECTION_INPUT, SIGNAL_CONTROL, 1),
        ("spare", DIRECTION_INPUT, SIGNAL_CONTROL, 1),
        ("out", DIRECTION_OUTPUT, SIGNAL_AUDIO, 2),
        ("copied", DIRECTION_OUTPUT, SIGNAL_CONTROL, 1),
    ]
    .map(|(name, direction, signal, channels)| (name.to_string(), direction, signal, channels));
    assert_eq!(ports, expected, "because ports keep their declared order");

    let level = patch.port(2).unwrap();
    assert_eq!(
        (level.default_value, level.min_value, level.max_value),
        (0.5, 0.0, 2.0)
    );
    assert!(level.has_min && level.has_max);
    let spare = patch.port(3).unwrap();
    assert_eq!(spare.default_value, 3.0);
    assert!(
        !spare.has_min && !spare.has_max,
        "because this port declares no range"
    );
    assert!(patch.port(6).is_none(), "because there are six ports");
}

#[test]
fn prepared_patch_handle_plays_through_its_own_ports() {
    let patch = Patch::open(EFFECT);
    let engine = patch.prepare();
    assert_eq!(patch.error(), "", "because the patch prepares");
    let audio = [[0.5_f32; FRAMES], [-0.25_f32; FRAMES]];
    let level = [2.0_f32; FRAMES];
    let spare = [0.75_f32; FRAMES];
    let audio_channels = audio.each_ref().map(|channel| channel.as_ptr());
    let level_channels = [level.as_ptr()];
    let spare_channels = [spare.as_ptr()];
    let input = |channels: &[*const f32], bus_index| DandrumKernelInputBusView {
        name: std::ptr::null(),
        channels: channels.as_ptr(),
        channel_count: channels.len(),
        frame_capacity: FRAMES,
        bus_index,
    };
    let inputs = [
        input(&audio_channels, 0),
        input(&level_channels, 1),
        input(&spare_channels, 2),
    ];
    let mut rendered = [[0.0_f32; FRAMES]; 2];
    let mut copied = [0.0_f32; FRAMES];
    let rendered_channels = rendered.each_mut().map(|channel| channel.as_mut_ptr());
    let copied_channels = [copied.as_mut_ptr()];
    let output = |channels: &[*mut f32], bus_index| DandrumKernelOutputBusView {
        name: std::ptr::null(),
        channels: channels.as_ptr(),
        channel_count: channels.len(),
        frame_capacity: FRAMES,
        bus_index,
    };
    let outputs = [output(&rendered_channels, 0), output(&copied_channels, 1)];
    let frames =
        unsafe { dandrum_kernel_render(engine, inputs.as_ptr(), 3, outputs.as_ptr(), 2, FRAMES) };
    unsafe { dandrum_kernel_destroy(engine) };
    assert_eq!(frames, FRAMES);
    assert_eq!(
        rendered.map(|channel| channel[FRAMES - 1]),
        [1.0, -0.5],
        "because the level input doubles the audio input"
    );
    assert_eq!(
        copied[FRAMES - 1],
        0.75,
        "because a control output carries the control input"
    );
}

#[test]
fn a_root_event_input_plays_host_notes() {
    let yaml = include_str!("../../../../../examples/patches/polyphonic-pad.yaml");
    let patch = Patch::open(yaml);
    let engine = patch.prepare();
    assert_eq!(patch.error(), "");
    let mut rendered = [[0.0_f32; FRAMES]; 2];
    let channels = rendered.each_mut().map(|channel| channel.as_mut_ptr());
    let output = DandrumKernelOutputBusView {
        name: std::ptr::null(),
        channels: channels.as_ptr(),
        channel_count: 2,
        frame_capacity: FRAMES,
        bus_index: 0,
    };
    let mut peak = 0.0_f32;
    assert!(unsafe { dandrum_kernel_note_on_at(engine, 60, 100, 0) });
    for _ in 0..100 {
        unsafe { dandrum_kernel_render(engine, std::ptr::null(), 0, &output, 1, FRAMES) };
        peak = unsafe { std::ptr::read_volatile(&rendered) }[0]
            .iter()
            .fold(peak, |peak, sample| peak.max(sample.abs()));
    }
    unsafe { dandrum_kernel_destroy(engine) };
    assert!(peak > 0.01, "because the note sounds, got a peak of {peak}");
}

#[test]
fn a_failed_patch_handle_says_why() {
    let broken = Patch::open("ports: [");
    assert_ne!(broken.error(), "", "because this is not YAML");
    assert_eq!(unsafe { dandrum_patch_port_count(broken.0) }, 0);
    assert_eq!(text(unsafe { dandrum_patch_name(broken.0) }), "");
    let reason = broken.error();
    assert!(broken.prepare().is_null());
    assert_eq!(broken.error(), reason, "because the reason stays");

    let latin1 = [0xff_u8];
    let not_text = Patch(unsafe { dandrum_patch_open(latin1.as_ptr(), 1, c".".as_ptr()) });
    assert!(not_text.error().contains("utf-8"), "{}", not_text.error());

    let unknown = Patch::open(&EFFECT.replace("type: gain", "type: no_such_module"));
    assert!(unknown.prepare().is_null());
    assert!(
        unknown.error().contains("no_such_module"),
        "because the message names the unknown module, got {}",
        unknown.error()
    );

    let missing_package =
        Patch::open(&EFFECT.replace("type: gain", "type: $LIB/missing/no-such-module.yaml"));
    assert!(missing_package.prepare().is_null());
    assert_ne!(missing_package.error(), "");

    let variable = Patch::open(&EFFECT.replace(
        "signal: audio, channels: 2, maps_to",
        "signal: audio, channels: $channels, maps_to",
    ));
    assert_eq!(
        variable.port(0).map(|port| port.channel_count),
        Some(0),
        "because the count is not fixed"
    );
    assert!(variable.prepare().is_null());
    assert_ne!(
        variable.error(),
        "",
        "because a host port needs a fixed channel count"
    );

    let good = Patch::open(EFFECT);
    let refused = unsafe { dandrum_patch_prepare(good.0, 0, FRAMES as u32) };
    assert!(refused.is_null());
    assert_eq!(good.error(), INVALID_SETTINGS_MESSAGE);
    unsafe { dandrum_kernel_destroy(good.prepare()) };
    assert_eq!(good.error(), "", "because a later success clears the error");
}

#[test]
fn a_patch_handle_that_cannot_play_live_names_the_module() {
    let stereo_follower = "ports:\n  - { name: in, direction: input, signal: audio, channels: 2, maps_to: detector.audio_in }\n  - { name: level, direction: output, signal: control, channels: 2, maps_from: detector.value }\nmodules:\n  - { id: detector, type: envelope_follower, static: { channels: 2 } }\nconnections: []\n";
    let patch = Patch::open(stereo_follower);
    assert_eq!(patch.error(), "");
    assert!(patch.prepare().is_null());
    assert!(
        patch.error().starts_with(NOT_LIVE_MESSAGE)
            && patch.error().contains("envelope_follower 'detector'"),
        "because the message names the module, got {}",
        patch.error()
    );
}

#[test]
fn a_patch_with_a_script_plays_live_and_tells_of_its_failures() {
    let scripted = include_str!("../../../../../examples/patches/script-velocity-map.yaml");
    let problem_of = |yaml: &str| {
        let instrument = Patch::open(yaml).prepare();
        assert!(!instrument.is_null());
        let mut told = [0; 300];
        let length = unsafe {
            (*instrument).runtime.note_on(60, 100);
            let frames = (*instrument)
                .runtime
                .render_root_buses(&[], &mut [vec![vec![0.0; FRAMES]]]);
            assert_eq!(frames, FRAMES);
            let length =
                dandrum_kernel_take_script_problem(instrument, told.as_mut_ptr(), told.len());
            dandrum_kernel_destroy(instrument);
            length
        };
        let told = unsafe { std::ffi::CStr::from_ptr(told.as_ptr()) }
            .to_str()
            .unwrap()
            .to_owned();
        assert_eq!(told.len(), length);
        told
    };
    assert_eq!(problem_of(scripted), "");
    let told = problem_of(&scripted.replacen("fn process(ctx) {", "fn process(ctx) { loop {}", 1));
    assert!(told.contains("budget"), "{told}");
}

#[test]
fn a_panic_on_a_patch_becomes_a_failure() {
    let result = or_failure::<()>(|| panic!("expected by this test"));
    assert_eq!(result, Err(PANIC_MESSAGE.to_string()));
}

#[test]
fn an_unavailable_module_library_is_explained() {
    let message = library_failure(ModuleLibrarySeedError::MissingHomeDirectory);
    assert!(
        message.contains("DANDRUM_MODULE_LIBRARY_ROOT"),
        "because the message says how to set the library's place, got {message}"
    );
}

#[test]
fn null_patch_handles_are_safe() {
    let null = std::ptr::null_mut();
    unsafe {
        assert!(dandrum_patch_open(std::ptr::null(), 0, c".".as_ptr()).is_null());
        assert!(dandrum_patch_open(EFFECT.as_ptr(), EFFECT.len(), std::ptr::null()).is_null());
        assert_eq!(text(dandrum_patch_error(null)), "");
        assert_eq!(text(dandrum_patch_name(null)), "");
        assert_eq!(dandrum_patch_port_count(null), 0);
        assert!(!dandrum_patch_port(null, 0, std::ptr::null_mut()));
        assert!(dandrum_patch_prepare(null, SAMPLE_RATE_HZ, 1).is_null());
        dandrum_patch_destroy(null);
        let patch = Patch::open(EFFECT);
        assert!(!dandrum_patch_port(patch.0, 0, std::ptr::null_mut()));
    }
}

/// Every checked-in patch either plays or says why it cannot.
#[test]
fn every_example_patch_opens_with_a_result() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/patches");
    let c_directory = CString::new(directory.to_str().unwrap()).unwrap();
    let mut playable = 0;
    for entry in std::fs::read_dir(&directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "yaml") {
            continue;
        }
        let patch = Patch::open_in(&std::fs::read_to_string(&path).unwrap(), &c_directory);
        let engine = patch.prepare();
        eprintln!("{}: {:?}", path.display(), patch.error());
        assert_ne!(
            engine.is_null(),
            patch.error().is_empty(),
            "because {} either plays or has a reason",
            path.display()
        );
        playable += usize::from(!engine.is_null());
        unsafe { dandrum_kernel_destroy(engine) };
    }
    assert!(playable > 30, "because most examples play, got {playable}");
}
