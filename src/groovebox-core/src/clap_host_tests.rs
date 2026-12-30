//! A plugin made of plain functions, to see what the host does for one. The test
//! in `tests/dandrum_plugins.rs` hosts real ones.
use super::*;
use std::cell::RefCell;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 64;
const PARAMETER: u32 = 70;
const MISSING_THREAD: &str = "called on the wrong thread";

#[derive(Default)]
struct Fake {
    host: Option<&'static clap_host>,
    level: f64,
    calls: Vec<&'static str>,
    events: Vec<(u32, String)>,
    timer: Option<u32>,
    pipe: [i32; 2],
    dialects: clap_note_dialect,
    preferred: clap_note_dialect,
    transport: Option<(f64, i64, u32)>,
    fail: Option<&'static str>,
    size: (u32, u32),
}

// Each test runs on its own thread, so each has its own plugin.
thread_local!(static FAKE: RefCell<Fake> = RefCell::default());

fn fake<R>(use_it: impl FnOnce(&mut Fake) -> R) -> R {
    FAKE.with_borrow_mut(use_it)
}
fn call(name: &'static str) -> bool {
    fake(|fake| {
        fake.calls.push(name);
        fake.fail != Some(name)
    })
}
fn host_extension<T>(id: &CStr) -> &'static T {
    let host = fake(|fake| fake.host).expect("the plugin was created");
    unsafe {
        let get = host.get_extension.expect("a host has extensions");
        get(host, id.as_ptr())
            .cast::<T>()
            .as_ref()
            .expect("the host has it")
    }
}
fn is_on(audio: bool) -> bool {
    let check: &clap_host_thread_check = host_extension(CLAP_EXT_THREAD_CHECK);
    let host = fake(|fake| fake.host).expect("the plugin was created");
    let is = if audio {
        check.is_audio_thread
    } else {
        check.is_main_thread
    };
    unsafe { is.expect("both are given")(host) }
}

unsafe extern "C" fn init(_: *const clap_plugin) -> bool {
    assert!(is_on(false), "{MISSING_THREAD}");
    call("init")
}
unsafe extern "C" fn destroy(_: *const clap_plugin) {
    call("destroy");
}
unsafe extern "C" fn activate(_: *const clap_plugin, rate: f64, _: u32, most: u32) -> bool {
    assert_eq!((rate, most), (RATE, FRAMES as u32));
    call("activate")
}
unsafe extern "C" fn deactivate(_: *const clap_plugin) {
    call("deactivate");
}
unsafe extern "C" fn start_processing(_: *const clap_plugin) -> bool {
    assert!(is_on(true), "{MISSING_THREAD}");
    call("start")
}
unsafe extern "C" fn stop_processing(_: *const clap_plugin) {
    assert!(is_on(true), "{MISSING_THREAD}");
    call("stop");
}
unsafe extern "C" fn on_main_thread(_: *const clap_plugin) {
    call("main thread");
}

fn read_events(list: *const clap_input_events) {
    unsafe {
        let size = (*list).size.expect("a list has a size")(list);
        for index in 0..size {
            let event = (*list).get.expect("a list has events")(list, index);
            let text = match (*event).type_ {
                CLAP_EVENT_PARAM_VALUE => {
                    let event = &*event.cast::<clap_event_param_value>();
                    fake(|fake| fake.level = event.value);
                    format!("parameter {} {}", event.param_id, event.value)
                }
                CLAP_EVENT_MIDI => format!("midi {:?}", (*event.cast::<clap_event_midi>()).data),
                kind => {
                    let note = &*event.cast::<clap_event_note>();
                    let name = if kind == CLAP_EVENT_NOTE_ON {
                        "on"
                    } else {
                        "off"
                    };
                    format!("{name} {} {} {}", note.channel, note.key, note.velocity)
                }
            };
            fake(|fake| fake.events.push(((*event).time, text)));
        }
        assert!((*list).get.expect("a list has events")(list, size).is_null());
    }
}

/// Multiplies its two channels by the level and adds the second input port, which
/// must be silent. Reports the level as a value it changed.
unsafe extern "C" fn process(
    _: *const clap_plugin,
    process: *const clap_process,
) -> clap_sys::process::clap_process_status {
    assert!(is_on(true), "{MISSING_THREAD}");
    unsafe {
        let process = &*process;
        read_events(process.in_events);
        let inputs = std::slice::from_raw_parts(process.audio_inputs, 2);
        let output = &*process.audio_outputs;
        assert_eq!(
            (process.audio_inputs_count, process.audio_outputs_count),
            (2, 1)
        );
        for channel in 0..2 {
            for frame in 0..process.frames_count as usize {
                let input = *(*inputs[0].data32.add(channel)).add(frame);
                let side = *(*inputs[1].data32).add(frame);
                let level = fake(|fake| fake.level) as f32;
                *(*output.data32.add(channel)).add(frame) = input * level + side;
            }
        }
        let transport = &*process.transport;
        let (tempo, beats) = (transport.tempo, transport.song_pos_beats);
        fake(|fake| fake.transport = Some((tempo, beats, transport.flags)));
        let push = (*process.out_events).try_push.expect("events can be sent");
        let mut event: clap_event_param_value = std::mem::zeroed();
        event.header = header::<clap_event_param_value>(0, CLAP_EVENT_PARAM_VALUE);
        event.param_id = PARAMETER;
        event.value = 0.125;
        assert!(push(process.out_events, std::ptr::from_ref(&event).cast()));
    }
    i32::from(call("process"))
}

static FAKE_PARAMS: clap_plugin_params = clap_plugin_params {
    count: Some(params_count),
    get_info: Some(params_info),
    get_value: Some(params_value),
    value_to_text: Some(params_text),
    text_to_value: None,
    flush: Some(params_flush),
};
unsafe extern "C" fn params_count(_: *const clap_plugin) -> u32 {
    2
}
unsafe extern "C" fn params_info(
    _: *const clap_plugin,
    index: u32,
    info: *mut clap_param_info,
) -> bool {
    let info = unsafe { &mut *info };
    info.id = PARAMETER + index;
    info.name[0] = b'L' as c_char;
    info.max_value = 2.0;
    info.default_value = 1.0;
    info.flags = CLAP_PARAM_IS_AUTOMATABLE;
    true
}
unsafe extern "C" fn params_value(_: *const clap_plugin, id: u32, value: *mut f64) -> bool {
    unsafe { *value = fake(|fake| fake.level) };
    id == PARAMETER
}
unsafe extern "C" fn params_text(
    _: *const clap_plugin,
    id: u32,
    _: f64,
    text: *mut c_char,
    _: u32,
) -> bool {
    unsafe { *text = b'x' as c_char };
    id == PARAMETER
}
unsafe extern "C" fn params_flush(
    _: *const clap_plugin,
    input: *const clap_input_events,
    _: *const clap_output_events,
) {
    call("flush");
    read_events(input);
}

static FAKE_AUDIO_PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports {
    count: Some(audio_port_count),
    get: Some(audio_port),
};
unsafe extern "C" fn audio_port_count(_: *const clap_plugin, is_input: bool) -> u32 {
    if is_input { 2 } else { 1 }
}
unsafe extern "C" fn audio_port(
    _: *const clap_plugin,
    index: u32,
    _: bool,
    info: *mut clap_audio_port_info,
) -> bool {
    unsafe { (*info).channel_count = 2 - index };
    true
}

static FAKE_NOTE_PORTS: clap_plugin_note_ports = clap_plugin_note_ports {
    count: None,
    get: Some(note_port),
};
unsafe extern "C" fn note_port(
    _: *const clap_plugin,
    _: u32,
    _: bool,
    info: *mut clap_note_port_info,
) -> bool {
    let (dialects, preferred) = fake(|fake| (fake.dialects, fake.preferred));
    unsafe {
        (*info).supported_dialects = dialects;
        (*info).preferred_dialect = preferred;
    }
    true
}

static FAKE_STATE: clap_plugin_state = clap_plugin_state {
    save: Some(state_save),
    load: Some(state_load),
};
unsafe extern "C" fn state_save(_: *const clap_plugin, stream: *const clap_ostream) -> bool {
    let bytes = fake(|fake| fake.level).to_le_bytes();
    let write = unsafe { (*stream).write }.expect("a stream can be written");
    let written = unsafe { write(stream, bytes.as_ptr().cast(), 8) };
    call("save") && written == 8
}
unsafe extern "C" fn state_load(_: *const clap_plugin, stream: *const clap_istream) -> bool {
    let mut bytes = [0_u8; 9];
    let read = unsafe { (*stream).read }.expect("a stream can be read");
    // Read in parts, as plugins may, and past the end.
    let counts = [5, 9, 9].map(|size| {
        let done = bytes.iter().rposition(|b| *b != 0).map_or(0, |_| 5);
        unsafe {
            read(
                stream,
                bytes[done..].as_mut_ptr().cast(),
                size.min(9 - done as u64),
            )
        }
    });
    assert_eq!(counts, [5, 3, 0]);
    fake(|fake| fake.level = f64::from_le_bytes(bytes[..8].try_into().expect("8 bytes")));
    call("load")
}

static FAKE_GUI: clap_plugin_gui = clap_plugin_gui {
    is_api_supported: Some(gui_supported),
    get_preferred_api: None,
    create: Some(gui_create),
    destroy: Some(gui_destroy),
    set_scale: None,
    get_size: Some(gui_size),
    can_resize: Some(gui_can_resize),
    get_resize_hints: None,
    adjust_size: Some(gui_adjust),
    set_size: Some(gui_set_size),
    set_parent: Some(gui_parent),
    set_transient: None,
    suggest_title: None,
    show: Some(gui_show),
    hide: None,
};
unsafe extern "C" fn gui_supported(_: *const clap_plugin, _: *const c_char, floats: bool) -> bool {
    !floats && fake(|fake| fake.fail != Some("gui supported"))
}
unsafe extern "C" fn gui_create(_: *const clap_plugin, _: *const c_char, _: bool) -> bool {
    call("gui create")
}
unsafe extern "C" fn gui_destroy(_: *const clap_plugin) {
    call("gui destroy");
}
unsafe extern "C" fn gui_size(_: *const clap_plugin, width: *mut u32, height: *mut u32) -> bool {
    unsafe { (*width, *height) = (300, 200) };
    true
}
unsafe extern "C" fn gui_can_resize(_: *const clap_plugin) -> bool {
    true
}
unsafe extern "C" fn gui_adjust(_: *const clap_plugin, _: *mut u32, height: *mut u32) -> bool {
    unsafe { *height = 250 };
    true
}
unsafe extern "C" fn gui_set_size(_: *const clap_plugin, width: u32, height: u32) -> bool {
    fake(|fake| fake.size = (width, height));
    true
}
unsafe extern "C" fn gui_parent(_: *const clap_plugin, window: *const clap_window) -> bool {
    assert_eq!(unsafe { (*window).specific.ptr } as usize, 77);
    call("gui parent")
}
unsafe extern "C" fn gui_show(_: *const clap_plugin) -> bool {
    call("gui show")
}

static FAKE_LATENCY: clap_plugin_latency = clap_plugin_latency {
    get: Some(latency_get),
};
unsafe extern "C" fn latency_get(_: *const clap_plugin) -> u32 {
    33
}
static FAKE_TIMERS: clap_plugin_timer_support = clap_plugin_timer_support {
    on_timer: Some(on_timer),
};
unsafe extern "C" fn on_timer(_: *const clap_plugin, id: u32) {
    assert_eq!(fake(|fake| fake.timer), Some(id));
    call("timer");
}
static FAKE_FDS: clap_plugin_posix_fd_support = clap_plugin_posix_fd_support { on_fd: Some(on_fd) };
unsafe extern "C" fn on_fd(_: *const clap_plugin, fd: i32, flags: u32) {
    assert_eq!((fd, flags), (fake(|fake| fake.pipe[0]), CLAP_POSIX_FD_READ));
    call("fd");
}

unsafe extern "C" fn fake_extension(_: *const clap_plugin, id: *const c_char) -> *const c_void {
    let id = unsafe { CStr::from_ptr(id) };
    if fake(|fake| fake.fail) == Some("extensions") {
        null()
    } else if id == CLAP_EXT_PARAMS {
        std::ptr::from_ref(&FAKE_PARAMS).cast()
    } else if id == CLAP_EXT_AUDIO_PORTS {
        std::ptr::from_ref(&FAKE_AUDIO_PORTS).cast()
    } else if id == CLAP_EXT_NOTE_PORTS {
        std::ptr::from_ref(&FAKE_NOTE_PORTS).cast()
    } else if id == CLAP_EXT_STATE {
        std::ptr::from_ref(&FAKE_STATE).cast()
    } else if id == CLAP_EXT_GUI {
        std::ptr::from_ref(&FAKE_GUI).cast()
    } else if id == CLAP_EXT_LATENCY {
        std::ptr::from_ref(&FAKE_LATENCY).cast()
    } else if id == CLAP_EXT_TIMER_SUPPORT {
        std::ptr::from_ref(&FAKE_TIMERS).cast()
    } else if id == CLAP_EXT_POSIX_FD_SUPPORT {
        std::ptr::from_ref(&FAKE_FDS).cast()
    } else {
        null()
    }
}

static PLUGIN: clap_plugin = clap_plugin {
    desc: null(),
    plugin_data: std::ptr::null_mut(),
    init: Some(init),
    destroy: Some(destroy),
    activate: Some(activate),
    deactivate: Some(deactivate),
    start_processing: Some(start_processing),
    stop_processing: Some(stop_processing),
    reset: None,
    process: Some(process),
    get_extension: Some(fake_extension),
    on_main_thread: Some(on_main_thread),
};
static FACTORY: clap_plugin_factory = clap_plugin_factory {
    get_plugin_count: None,
    get_plugin_descriptor: None,
    create_plugin: Some(create_plugin),
};
unsafe extern "C" fn create_plugin(
    _: *const clap_plugin_factory,
    host: *const clap_host,
    id: *const c_char,
) -> *const clap_plugin {
    fake(|fake| fake.host = unsafe { host.as_ref() });
    if unsafe { CStr::from_ptr(id) } == c"fake" {
        &PLUGIN
    } else {
        null()
    }
}

fn open() -> Box<ClapPlugin> {
    fake(|fake| fake.level = 1.0);
    ClapPlugin::create(&FACTORY, "fake").expect("the plugin opens")
}
fn active() -> Box<ClapPlugin> {
    let plugin = open();
    plugin
        .activate(RATE, FRAMES as u32)
        .expect("the plugin activates");
    plugin
}
fn message(frame: u32, bytes: [u8; 3]) -> MidiInput {
    MidiInput { frame, bytes }
}
/// Plays a block of 0.5 on the left and -0.25 on the right.
fn play(plugin: &ClapPlugin, midi: &[MidiInput]) -> (f32, f32) {
    let (mut left, mut right) = ([0.5; FRAMES], [-0.25; FRAMES]);
    let at = Transport {
        tempo: 90.0,
        beats: 1.5,
        is_playing: true,
    };
    plugin.process(&mut [&mut left, &mut right], midi, at);
    assert!(left.iter().all(|s| *s == left[0]) && right.iter().all(|s| *s == right[0]));
    (left[0], right[0])
}
fn calls() -> Vec<&'static str> {
    fake(|fake| std::mem::take(&mut fake.calls))
}
fn events() -> Vec<(u32, String)> {
    fake(|fake| std::mem::take(&mut fake.events))
}

#[test]
fn a_plugin_lives_in_the_order_that_clap_requires() {
    let plugin = active();
    play(&plugin, &[]);
    play(&plugin, &[]);
    plugin
        .activate(RATE, FRAMES as u32)
        .expect("the plugin activates again");
    drop(plugin);
    assert_eq!(
        calls(),
        [
            "init",
            "activate",
            "start",
            "process",
            "process",
            "stop",
            "deactivate",
            "activate",
            "deactivate",
            "destroy"
        ]
    );
}

#[test]
fn audio_passes_through_the_main_ports_with_the_level() {
    let plugin = active();
    assert_eq!(plugin.main_channels(), (2, 2));
    assert_eq!(play(&plugin, &[]), (0.5, -0.25));
    plugin.set_value(0, 0.5);
    assert_eq!(play(&plugin, &[]), (0.25, -0.125));
    let beats = CLAP_BEATTIME_FACTOR * 3 / 2;
    let flags =
        CLAP_TRANSPORT_HAS_TEMPO | CLAP_TRANSPORT_HAS_BEATS_TIMELINE | CLAP_TRANSPORT_IS_PLAYING;
    assert_eq!(fake(|fake| fake.transport), Some((90.0, beats, flags)));
}

#[test]
fn a_plugin_that_cannot_run_is_silent() {
    let inactive = open();
    assert_eq!(play(&inactive, &[]), (0.0, 0.0));
    for failure in ["start", "process"] {
        fake(|fake| fake.fail = Some(failure));
        assert_eq!(play(&active(), &[]), (0.0, 0.0), "{failure}");
    }
    fake(|fake| fake.fail = None);
    let mut long = [1.0; FRAMES + 1];
    active().process(&mut [&mut long], &[], Transport::default());
    assert_eq!(long, [0.0; FRAMES + 1], "longer than it was prepared for");
}

#[test]
fn a_plugin_that_fails_to_open_or_activate_says_so() {
    let error = |result: Result<Box<ClapPlugin>, String>| result.err().expect("it fails");
    assert_eq!(
        error(ClapPlugin::create(&FACTORY, "other")),
        "the file has no plugin \"other\""
    );
    fake(|fake| fake.fail = Some("init"));
    assert_eq!(
        error(ClapPlugin::create(&FACTORY, "fake")),
        "the plugin failed to start"
    );
    assert_eq!(calls(), ["init", "destroy"]);
    fake(|fake| fake.fail = Some("activate"));
    let error = open().activate(RATE, FRAMES as u32);
    assert_eq!(error, Err("the plugin failed to activate".into()));
}

#[test]
fn files_that_are_not_plugins_are_refused() {
    let missing = descriptions(Path::new("/no/such.clap")).expect_err("there is no file");
    assert!(missing.starts_with("/no/such.clap: "), "{missing}");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(descriptions(&source).is_err());
}

#[test]
fn notes_are_sent_in_the_form_that_the_plugin_takes() {
    let midi = [
        message(1, [0x92, 60, 127]),
        message(2, [0xB2, 1, 5]),
        message(3, [0x92, 60, 0]),
        message(4, [0x82, 61, 0]),
        message(999, [0xE2, 0, 64]),
    ];
    let play_with = |dialects, preferred| {
        fake(|fake| (fake.dialects, fake.preferred) = (dialects, preferred));
        play(&active(), &midi);
        events()
    };
    let owned = |events: &[(u32, &str)]| -> Vec<(u32, String)> {
        events
            .iter()
            .map(|(time, text)| (*time, (*text).into()))
            .collect()
    };
    let as_midi = owned(&[
        (1, "midi [146, 60, 127]"),
        (2, "midi [178, 1, 5]"),
        (3, "midi [146, 60, 0]"),
        (4, "midi [130, 61, 0]"),
        (63, "midi [226, 0, 64]"),
    ]);
    let as_notes = owned(&[(1, "on 2 60 1"), (3, "off 2 60 0"), (4, "off 2 61 0")]);
    let both = CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI;
    assert_eq!(
        play_with(CLAP_NOTE_DIALECT_MIDI, CLAP_NOTE_DIALECT_MIDI),
        as_midi
    );
    assert_eq!(play_with(both, CLAP_NOTE_DIALECT_MIDI), as_midi);
    assert_eq!(
        play_with(CLAP_NOTE_DIALECT_CLAP, CLAP_NOTE_DIALECT_CLAP),
        as_notes
    );
    let mixed = play_with(both, CLAP_NOTE_DIALECT_CLAP);
    assert_eq!(mixed.len(), 5);
    assert_eq!((&mixed[0], &mixed[1]), (&as_notes[0], &as_midi[1]));
    assert_eq!(play_with(0, 0), []);
}

#[test]
fn a_note_end_fits_when_a_block_is_full() {
    fake(|fake| fake.dialects = CLAP_NOTE_DIALECT_MIDI);
    let mut midi = vec![message(0, [0x90, 60, 1]); MAX_EVENTS];
    midi.push(message(1, [0x80, 60, 0]));
    play(&active(), &midi);
    let events = events();
    assert_eq!(events.len(), MAX_EVENTS - EVENTS_KEPT_FOR_ENDS + 1);
    assert_eq!(events.last(), Some(&(1, "midi [128, 60, 0]".into())));
}

#[test]
fn parameters_are_listed_limited_and_named() {
    let plugin = open();
    let listed = plugin.parameters();
    assert_eq!(listed.len(), 2);
    assert_eq!((listed[0].id, listed[0].name.as_str()), (PARAMETER, "L"));
    assert_eq!((listed[0].maximum, listed[0].is_automatable), (2.0, true));
    plugin.set_value(0, 9.0);
    assert_eq!(plugin.value(0), 2.0);
    plugin.set_value(0, f64::NAN);
    plugin.set_value(9, 1.0);
    assert_eq!((plugin.value(0), plugin.value(9)), (2.0, 0.0));
    assert_eq!(plugin.value_text(0, 0.5), "x");
    assert_eq!(
        plugin.value_text(1, 0.5),
        "0.50",
        "the plugin gives no text"
    );
}

#[test]
fn values_reach_a_plugin_that_is_not_active() {
    let plugin = open();
    plugin.set_value(0, 0.5);
    plugin.pump();
    assert_eq!(calls(), ["init", "flush"]);
    assert_eq!(events(), [(0, format!("parameter {PARAMETER} 0.5"))]);
    plugin.pump();
    assert_eq!(calls(), [""; 0], "once is enough");
}

#[test]
fn a_value_changed_by_the_plugin_is_reported_once() {
    let plugin = active();
    play(&plugin, &[]);
    assert_eq!(plugin.value(0), 0.125);
    assert!(plugin.pump().values_changed);
    assert_eq!(plugin.pump(), Requests::default());
}

#[test]
fn state_is_saved_with_the_latest_values_and_loaded() {
    let plugin = open();
    plugin.set_value(0, 1.7);
    let state = plugin.save_state().expect("the plugin saves");
    assert_eq!(state, 1.7_f64.to_le_bytes());
    plugin.set_value(0, 0.1);
    assert!(plugin.load_state(&state));
    assert_eq!(plugin.value(0), 1.7);
    plugin.pump();
    assert_eq!(
        plugin.value(0),
        1.7,
        "the value set before the state is gone"
    );
    fake(|fake| fake.fail = Some("save"));
    assert_eq!(plugin.save_state(), None);
}

#[test]
fn requests_from_the_plugin_reach_the_app() {
    let plugin = open();
    let host = fake(|fake| fake.host).expect("the plugin was created");
    let params: &clap_host_params = host_extension(CLAP_EXT_PARAMS);
    let gui: &clap_host_gui = host_extension(CLAP_EXT_GUI);
    let latency: &clap_host_latency = host_extension(CLAP_EXT_LATENCY);
    let ports: &clap_host_audio_ports = host_extension(CLAP_EXT_AUDIO_PORTS);
    let notes: &clap_host_note_ports = host_extension(CLAP_EXT_NOTE_PORTS);
    let state: &clap_host_state = host_extension(CLAP_EXT_STATE);
    let log: &clap_host_log = host_extension(CLAP_EXT_LOG);
    calls();
    fake(|fake| fake.level = 0.75);
    unsafe {
        host.request_callback.expect("given")(host);
        host.request_process.expect("given")(host);
        params.rescan.expect("given")(host, CLAP_PARAM_RESCAN_VALUES);
        params.clear.expect("given")(host, 0, CLAP_PARAM_CLEAR_ALL);
        params.request_flush.expect("given")(host);
        latency.changed.expect("given")(host);
        assert!(ports.is_rescan_flag_supported.expect("given")(host, 0));
        ports.rescan.expect("given")(host, 0);
        let dialects = notes.supported_dialects.expect("given")(host);
        assert_eq!(dialects, CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI);
        state.mark_dirty.expect("given")(host);
        log.log.expect("given")(host, CLAP_LOG_WARNING, c"a test".as_ptr());
        gui.resize_hints_changed.expect("given")(host);
        assert!(gui.request_resize.expect("given")(host, 640, 480));
        assert!(!gui.request_show.expect("given")(host));
        gui.closed.expect("given")(host, false);
        let get = host.get_extension.expect("given");
        assert!(get(host, c"unknown".as_ptr()).is_null());
        assert!(get(host, null()).is_null());
    }
    assert_eq!(
        plugin.pump(),
        Requests {
            restart: true,
            values_changed: true,
            latency_changed: true,
            editor_closed: true,
            width: 640,
            height: 480,
        }
    );
    assert_eq!(calls(), ["main thread", "flush"]);
    assert_eq!(plugin.value(0), 0.75);
    assert_eq!(plugin.latency(), 33);
    assert_eq!(plugin.pump(), Requests::default());
}

#[test]
fn timers_run_when_due_until_they_are_removed() {
    let plugin = open();
    let host = fake(|fake| fake.host).expect("the plugin was created");
    let timers: &clap_host_timer_support = host_extension(CLAP_EXT_TIMER_SUPPORT);
    let (add, remove) = (
        timers.register_timer.expect("given"),
        timers.unregister_timer.expect("given"),
    );
    calls();
    unsafe {
        assert!(!add(host, 1, std::ptr::null_mut()));
        let mut id = 0;
        assert!(add(host, 1, &mut id));
        fake(|fake| fake.timer = Some(id));
        plugin.pump();
        assert_eq!(calls(), [""; 0], "not due yet");
        std::thread::sleep(SHORTEST_TIMER * 2);
        plugin.pump();
        assert_eq!(calls(), ["timer"]);
        assert!(remove(host, id));
        assert!(!remove(host, id));
        std::thread::sleep(SHORTEST_TIMER * 2);
        plugin.pump();
        assert_eq!(calls(), [""; 0]);
    }
}

#[cfg(unix)]
#[test]
fn a_watched_file_wakes_the_plugin_when_it_has_data() {
    let plugin = open();
    let host = fake(|fake| fake.host).expect("the plugin was created");
    let fds: &clap_host_posix_fd_support = host_extension(CLAP_EXT_POSIX_FD_SUPPORT);
    calls();
    unsafe {
        let mut pipe = [0; 2];
        assert_eq!(libc::pipe(pipe.as_mut_ptr()), 0);
        fake(|fake| fake.pipe = pipe);
        let register = fds.register_fd.expect("given");
        assert!(register(host, pipe[0], CLAP_POSIX_FD_WRITE));
        assert!(
            !register(host, pipe[0], CLAP_POSIX_FD_READ),
            "already there"
        );
        assert!(fds.modify_fd.expect("given")(
            host,
            pipe[0],
            CLAP_POSIX_FD_READ
        ));
        assert!(!fds.modify_fd.expect("given")(host, -5, CLAP_POSIX_FD_READ));
        plugin.pump();
        assert_eq!(calls(), [""; 0], "nothing to read");
        assert_eq!(libc::write(pipe[1], c"x".as_ptr().cast(), 1), 1);
        plugin.pump();
        assert_eq!(calls(), ["fd"]);
        assert!(fds.unregister_fd.expect("given")(host, pipe[0]));
        assert!(!fds.unregister_fd.expect("given")(host, pipe[0]));
        plugin.pump();
        assert_eq!(calls(), [""; 0]);
        assert_eq!(pipe.map(|fd| libc::close(fd)), [0, 0]);
    }
}

#[test]
fn an_editor_opens_in_a_window_of_the_app_and_closes_with_the_plugin() {
    let plugin = open();
    calls();
    assert!(plugin.has_editor());
    assert_eq!(plugin.resize_editor(1, 1), None, "it is not open");
    assert_eq!(plugin.open_editor(77), Some((300, 200)));
    assert_eq!(plugin.open_editor(77), None, "it is open already");
    assert!(plugin.can_resize_editor());
    assert_eq!(plugin.resize_editor(400, 100), Some((400, 250)));
    assert_eq!(fake(|fake| fake.size), (400, 250));
    drop(plugin);
    assert_eq!(
        calls(),
        [
            "gui create",
            "gui parent",
            "gui show",
            "gui destroy",
            "destroy"
        ]
    );
}

#[test]
fn an_editor_that_fails_is_not_left_open() {
    for (failure, expected) in [
        ("gui supported", vec![]),
        ("gui create", vec!["gui create"]),
        (
            "gui parent",
            vec!["gui create", "gui parent", "gui destroy"],
        ),
    ] {
        let plugin = open();
        calls();
        fake(|fake| fake.fail = Some(failure));
        assert_eq!(plugin.open_editor(77), None);
        assert_eq!(calls(), expected);
        fake(|fake| fake.fail = None);
    }
}

#[test]
fn a_plugin_without_extensions_still_opens() {
    fake(|fake| fake.fail = Some("extensions"));
    let plugin = active();
    assert_eq!(plugin.main_channels(), (0, 0));
    assert!(plugin.parameters().is_empty() && !plugin.has_editor());
    assert_eq!(
        (plugin.latency(), plugin.save_state()),
        (0, Some(Vec::new()))
    );
    assert!(!plugin.load_state(&[]));
    assert_eq!(plugin.pump(), Requests::default());
}

#[test]
fn values_reach_an_active_plugin_that_does_not_run() {
    let plugin = active();
    plugin.set_value(0, 1.7);
    plugin.pump();
    plugin.pass_on_values();
    assert_eq!(plugin.save_state(), Some(1.7_f64.to_le_bytes().to_vec()));
    assert_eq!(events().len(), 1);
    plugin.pass_on_values();
    assert_eq!(events().len(), 0, "a value is passed on once");
}
