//! Hosts CLAP plugins: lists what a file holds, and runs, saves and shows one plugin.
//!
//! `ClapPlugin` belongs to the main thread, except `process`, which the audio
//! thread may call, and the atomic parameter values, which any thread may use. The
//! caller must keep `process` from running during `activate`, `deactivate` or drop.

use std::cell::{Cell, UnsafeCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::gui::*;
use clap_sys::ext::latency::*;
use clap_sys::ext::log::*;
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::posix_fd_support::*;
use clap_sys::ext::state::*;
use clap_sys::ext::thread_check::*;
use clap_sys::ext::timer_support::*;
use clap_sys::factory::plugin_factory::*;
use clap_sys::fixedpoint::CLAP_BEATTIME_FACTOR;
use clap_sys::host::clap_host;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::{CLAP_PROCESS_ERROR, clap_process};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::{CLAP_VERSION, clap_version_is_compatible};
use serde::Serialize;

use crate::midi::*;
use crate::sequencer::MidiInput;

const HOST_NAME: &CStr = c"Dandrum Groovebox";
const HOST_VENDOR: &CStr = c"Dandrum";
const HOST_URL: &CStr = c"";
const HOST_VERSION: &CStr = c"0.1.0";
const ENTRY_SYMBOL: &[u8] = b"clap_entry\0";
const MAX_TEXT: usize = 256;
/// Timers can ask for less, but the app calls `pump` no more often than this.
const SHORTEST_TIMER: Duration = Duration::from_millis(10);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Description {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub is_instrument: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Parameter {
    pub id: u32,
    pub name: String,
    pub minimum: f64,
    pub maximum: f64,
    pub default: f64,
    pub is_stepped: bool,
    pub is_automatable: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Transport {
    pub tempo: f64,
    pub beats: f64,
    pub is_playing: bool,
}

/// What a plugin asked the app to do since the last `pump`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Requests {
    /// Deactivate and activate the plugin.
    pub restart: bool,
    pub values_changed: bool,
    pub latency_changed: bool,
    pub editor_closed: bool,
    /// The size wanted for the editor, or 0.
    pub width: u32,
    pub height: u32,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads text that a plugin gave as a pointer, which can be null.
unsafe fn text(pointer: *const c_char) -> String {
    if pointer.is_null() {
        String::new()
    } else {
        // SAFETY: the caller got a non-null pointer to C text from the plugin.
        unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned()
    }
}

/// Reads text from a fixed field, which a faulty plugin may not have ended.
fn field_text(field: &[c_char]) -> String {
    let bytes: Vec<u8> = field
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

// ---- Libraries ----

/// A loaded file. It is never unloaded: plugins may leave threads and toolkits
/// behind that run its code.
#[derive(Clone, Copy)]
struct Library {
    factory: &'static clap_plugin_factory,
}

fn library(path: &Path) -> Result<Library, String> {
    static LOADED: OnceLock<Mutex<HashMap<PathBuf, Library>>> = OnceLock::new();
    let mut loaded = lock(LOADED.get_or_init(Mutex::default));
    let path = path
        .canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if let Some(library) = loaded.get(&path) {
        return Ok(*library);
    }
    let library = load(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    loaded.insert(path, library);
    Ok(library)
}

fn load(path: &Path) -> Result<Library, String> {
    let c_path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    // SAFETY: loading a plugin runs its code, which is what the user asked for.
    // The library is leaked, so what it exports stays valid.
    unsafe {
        let library = Box::leak(Box::new(
            libloading::Library::new(path).map_err(|error| error.to_string())?,
        ));
        let entry = library
            .get::<*const clap_plugin_entry>(ENTRY_SYMBOL)
            .map_err(|_| "not a CLAP plugin")?;
        let entry = (*entry).as_ref().ok_or("not a CLAP plugin")?;
        if !clap_version_is_compatible(entry.clap_version) {
            return Err("made for a version of CLAP before 1.0".into());
        }
        if !entry.init.is_some_and(|init| init(c_path.as_ptr())) {
            return Err("the plugin file failed to start".into());
        }
        let factory = entry
            .get_factory
            .map_or(null(), |get| get(CLAP_PLUGIN_FACTORY_ID.as_ptr()))
            .cast::<clap_plugin_factory>();
        let factory = factory.as_ref().ok_or("the file has no plugins")?;
        Ok(Library { factory })
    }
}

/// Lists the plugins in a file.
pub fn descriptions(path: &Path) -> Result<Vec<Description>, String> {
    let factory = library(path)?.factory;
    // SAFETY: the factory and its descriptors live as long as the leaked library.
    unsafe {
        let count = factory.get_plugin_count.map_or(0, |count| count(factory));
        let get = factory.get_plugin_descriptor;
        Ok((0..count)
            .filter_map(|index| get.and_then(|get| get(factory, index).as_ref()))
            .map(|descriptor| describe(descriptor))
            .collect())
    }
}

unsafe fn describe(descriptor: &clap_plugin_descriptor) -> Description {
    // SAFETY: a descriptor holds C text, and a list of features that ends in null.
    unsafe {
        let mut is_instrument = false;
        let mut feature = descriptor.features;
        while !feature.is_null() && !(*feature).is_null() {
            is_instrument |= CStr::from_ptr(*feature)
                == clap_sys::plugin_features::CLAP_PLUGIN_FEATURE_INSTRUMENT;
            feature = feature.add(1);
        }
        Description {
            id: text(descriptor.id),
            name: text(descriptor.name),
            vendor: text(descriptor.vendor),
            version: text(descriptor.version),
            is_instrument,
        }
    }
}

// ---- What the plugin can call ----

struct Timer {
    id: u32,
    period: Duration,
    due: Instant,
}

struct Watched {
    fd: i32,
    flags: clap_posix_fd_flags,
}

/// The host side of one plugin. Its address is in `host.host_data`.
struct Host {
    host: clap_host,
    main_thread: usize,
    audio_thread: AtomicUsize,
    restart: AtomicBool,
    callback: AtomicBool,
    flush: AtomicBool,
    values_changed: AtomicBool,
    latency_changed: AtomicBool,
    editor_closed: AtomicBool,
    wanted_size: Mutex<Option<(u32, u32)>>,
    timers: Mutex<Vec<Timer>>,
    watched: Mutex<Vec<Watched>>,
}

/// Tells threads apart without allocating.
fn this_thread() -> usize {
    thread_local!(static MARK: u8 = const { 0 });
    MARK.with(|mark| std::ptr::from_ref(mark) as usize)
}

impl Host {
    fn new() -> Box<Self> {
        let mut host = Box::new(Self {
            host: clap_host {
                clap_version: CLAP_VERSION,
                host_data: std::ptr::null_mut(),
                name: HOST_NAME.as_ptr(),
                vendor: HOST_VENDOR.as_ptr(),
                url: HOST_URL.as_ptr(),
                version: HOST_VERSION.as_ptr(),
                get_extension: Some(get_extension),
                request_restart: Some(request_restart),
                request_process: Some(request_process),
                request_callback: Some(request_callback),
            },
            main_thread: this_thread(),
            audio_thread: AtomicUsize::new(0),
            restart: AtomicBool::new(false),
            callback: AtomicBool::new(false),
            flush: AtomicBool::new(false),
            values_changed: AtomicBool::new(false),
            latency_changed: AtomicBool::new(false),
            editor_closed: AtomicBool::new(false),
            wanted_size: Mutex::new(None),
            timers: Mutex::default(),
            watched: Mutex::default(),
        });
        host.host.host_data = std::ptr::from_mut(&mut *host).cast();
        host
    }

    /// # Safety
    /// `host` must be one that `Host::new` made and that still exists.
    unsafe fn from<'a>(host: *const clap_host) -> &'a Self {
        // SAFETY: as above, `host_data` is the address of the `Host`.
        unsafe { &*(*host).host_data.cast::<Self>() }
    }
}

// SAFETY, for every function below: a plugin calls them with the host pointer it
// was given, and the `Host` outlives the plugin.
unsafe extern "C" fn get_extension(_: *const clap_host, id: *const c_char) -> *const c_void {
    if id.is_null() {
        return null();
    }
    let id = unsafe { CStr::from_ptr(id) };
    if id == CLAP_EXT_THREAD_CHECK {
        std::ptr::from_ref(&THREAD_CHECK).cast()
    } else if id == CLAP_EXT_LOG {
        std::ptr::from_ref(&LOG).cast()
    } else if id == CLAP_EXT_PARAMS {
        std::ptr::from_ref(&PARAMS).cast()
    } else if id == CLAP_EXT_STATE {
        std::ptr::from_ref(&STATE).cast()
    } else if id == CLAP_EXT_LATENCY {
        std::ptr::from_ref(&LATENCY).cast()
    } else if id == CLAP_EXT_AUDIO_PORTS {
        std::ptr::from_ref(&AUDIO_PORTS).cast()
    } else if id == CLAP_EXT_NOTE_PORTS {
        std::ptr::from_ref(&NOTE_PORTS).cast()
    } else if id == CLAP_EXT_GUI {
        std::ptr::from_ref(&GUI).cast()
    } else if id == CLAP_EXT_TIMER_SUPPORT {
        std::ptr::from_ref(&TIMERS).cast()
    } else if cfg!(unix) && id == CLAP_EXT_POSIX_FD_SUPPORT {
        std::ptr::from_ref(&POSIX_FDS).cast()
    } else {
        null()
    }
}
unsafe extern "C" fn request_restart(host: *const clap_host) {
    unsafe { Host::from(host) }
        .restart
        .store(true, Ordering::Release);
}
/// Plugins are always processed, so there is nothing to wake.
unsafe extern "C" fn request_process(_: *const clap_host) {}
unsafe extern "C" fn request_callback(host: *const clap_host) {
    unsafe { Host::from(host) }
        .callback
        .store(true, Ordering::Release);
}

static THREAD_CHECK: clap_host_thread_check = clap_host_thread_check {
    is_main_thread: Some(is_main_thread),
    is_audio_thread: Some(is_audio_thread),
};
unsafe extern "C" fn is_main_thread(host: *const clap_host) -> bool {
    unsafe { Host::from(host) }.main_thread == this_thread()
}
unsafe extern "C" fn is_audio_thread(host: *const clap_host) -> bool {
    unsafe { Host::from(host) }
        .audio_thread
        .load(Ordering::Acquire)
        == this_thread()
}

static LOG: clap_host_log = clap_host_log { log: Some(log) };
unsafe extern "C" fn log(_: *const clap_host, severity: clap_log_severity, message: *const c_char) {
    if severity >= CLAP_LOG_WARNING {
        eprintln!("CLAP plugin: {}", unsafe { text(message) });
    }
}

static PARAMS: clap_host_params = clap_host_params {
    rescan: Some(params_rescan),
    clear: Some(params_clear),
    request_flush: Some(params_request_flush),
};
/// Reads the values again. The list stays as it was when the plugin was opened.
unsafe extern "C" fn params_rescan(host: *const clap_host, _: clap_param_rescan_flags) {
    unsafe { Host::from(host) }
        .values_changed
        .store(true, Ordering::Release);
}
unsafe extern "C" fn params_clear(_: *const clap_host, _: u32, _: clap_param_clear_flags) {}
unsafe extern "C" fn params_request_flush(host: *const clap_host) {
    unsafe { Host::from(host) }
        .flush
        .store(true, Ordering::Release);
}

/// State is read whenever a project is saved, so nothing needs marking.
static STATE: clap_host_state = clap_host_state {
    mark_dirty: Some(mark_dirty),
};
unsafe extern "C" fn mark_dirty(_: *const clap_host) {}

static LATENCY: clap_host_latency = clap_host_latency {
    changed: Some(latency_changed),
};
unsafe extern "C" fn latency_changed(host: *const clap_host) {
    unsafe { Host::from(host) }
        .latency_changed
        .store(true, Ordering::Release);
}

/// Ports are read again at each activation, so a change needs a restart.
static AUDIO_PORTS: clap_host_audio_ports = clap_host_audio_ports {
    is_rescan_flag_supported: Some(is_rescan_supported),
    rescan: Some(ports_rescan),
};
static NOTE_PORTS: clap_host_note_ports = clap_host_note_ports {
    supported_dialects: Some(supported_dialects),
    rescan: Some(ports_rescan),
};
unsafe extern "C" fn is_rescan_supported(_: *const clap_host, _: u32) -> bool {
    true
}
unsafe extern "C" fn ports_rescan(host: *const clap_host, _: u32) {
    unsafe { request_restart(host) };
}
unsafe extern "C" fn supported_dialects(_: *const clap_host) -> clap_note_dialect {
    CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI
}

static GUI: clap_host_gui = clap_host_gui {
    resize_hints_changed: Some(gui_hints_changed),
    request_resize: Some(gui_request_resize),
    request_show: Some(gui_refuse),
    request_hide: Some(gui_refuse),
    closed: Some(gui_closed),
};
unsafe extern "C" fn gui_hints_changed(_: *const clap_host) {}
unsafe extern "C" fn gui_request_resize(host: *const clap_host, width: u32, height: u32) -> bool {
    *lock(&unsafe { Host::from(host) }.wanted_size) = Some((width, height));
    true
}
unsafe extern "C" fn gui_refuse(_: *const clap_host) -> bool {
    false
}
unsafe extern "C" fn gui_closed(host: *const clap_host, _: bool) {
    unsafe { Host::from(host) }
        .editor_closed
        .store(true, Ordering::Release);
}

static TIMERS: clap_host_timer_support = clap_host_timer_support {
    register_timer: Some(register_timer),
    unregister_timer: Some(unregister_timer),
};
unsafe extern "C" fn register_timer(host: *const clap_host, period: u32, id: *mut u32) -> bool {
    if id.is_null() {
        return false;
    }
    let mut timers = lock(&unsafe { Host::from(host) }.timers);
    let new = timers.iter().map(|timer| timer.id + 1).max().unwrap_or(0);
    let period = Duration::from_millis(period.into()).max(SHORTEST_TIMER);
    timers.push(Timer {
        id: new,
        period,
        due: Instant::now() + period,
    });
    unsafe { *id = new };
    true
}
unsafe extern "C" fn unregister_timer(host: *const clap_host, id: u32) -> bool {
    let mut timers = lock(&unsafe { Host::from(host) }.timers);
    let before = timers.len();
    timers.retain(|timer| timer.id != id);
    timers.len() < before
}

static POSIX_FDS: clap_host_posix_fd_support = clap_host_posix_fd_support {
    register_fd: Some(register_fd),
    modify_fd: Some(modify_fd),
    unregister_fd: Some(unregister_fd),
};
unsafe extern "C" fn register_fd(host: *const clap_host, fd: i32, flags: u32) -> bool {
    let mut watched = lock(&unsafe { Host::from(host) }.watched);
    let is_new = watched.iter().all(|entry| entry.fd != fd);
    if is_new {
        watched.push(Watched { fd, flags });
    }
    is_new
}
unsafe extern "C" fn modify_fd(host: *const clap_host, fd: i32, flags: u32) -> bool {
    let mut watched = lock(&unsafe { Host::from(host) }.watched);
    let entry = watched.iter_mut().find(|entry| entry.fd == fd);
    entry.map(|entry| entry.flags = flags).is_some()
}
unsafe extern "C" fn unregister_fd(host: *const clap_host, fd: i32) -> bool {
    let mut watched = lock(&unsafe { Host::from(host) }.watched);
    let before = watched.len();
    watched.retain(|entry| entry.fd != fd);
    watched.len() < before
}

// ---- Events and streams ----

#[derive(Clone, Copy)]
#[repr(C)]
union InputEvent {
    header: clap_event_header,
    note: clap_event_note,
    midi: clap_event_midi,
    parameter: clap_event_param_value,
}

fn header<T>(time: u32, kind: clap_event_type) -> clap_event_header {
    clap_event_header {
        size: size_of::<T>() as u32,
        time,
        space_id: CLAP_CORE_EVENT_SPACE_ID,
        type_: kind,
        flags: 0,
    }
}

// SAFETY: `ctx` is the `Vec<InputEvent>` that `input_list` was made from.
unsafe extern "C" fn input_size(list: *const clap_input_events) -> u32 {
    unsafe { &*(*list).ctx.cast::<Vec<InputEvent>>() }.len() as u32
}
unsafe extern "C" fn input_get(
    list: *const clap_input_events,
    index: u32,
) -> *const clap_event_header {
    let events = unsafe { &*(*list).ctx.cast::<Vec<InputEvent>>() };
    events
        .get(index as usize)
        .map_or(null(), |event| std::ptr::from_ref(event).cast())
}
fn input_list(events: &Vec<InputEvent>) -> clap_input_events {
    clap_input_events {
        ctx: std::ptr::from_ref(events).cast_mut().cast(),
        size: Some(input_size),
        get: Some(input_get),
    }
}

// SAFETY: `ctx` is the `Values` that `output_list` was made from.
unsafe extern "C" fn output_push(
    list: *const clap_output_events,
    event: *const clap_event_header,
) -> bool {
    unsafe {
        let is_value = (*event).space_id == CLAP_CORE_EVENT_SPACE_ID
            && (*event).type_ == CLAP_EVENT_PARAM_VALUE;
        if is_value {
            let event = &*event.cast::<clap_event_param_value>();
            (*(*list).ctx.cast::<Values>()).changed_by_plugin(event.param_id, event.value);
        }
    }
    true
}
fn output_list(values: &Values) -> clap_output_events {
    clap_output_events {
        ctx: std::ptr::from_ref(values).cast_mut().cast(),
        try_push: Some(output_push),
    }
}

// SAFETY: `ctx` is a `Vec<u8>`, and `buffer` holds `size` bytes.
unsafe extern "C" fn stream_write(
    stream: *const clap_ostream,
    buffer: *const c_void,
    size: u64,
) -> i64 {
    unsafe {
        let bytes = std::slice::from_raw_parts(buffer.cast::<u8>(), size as usize);
        (*(*stream).ctx.cast::<Vec<u8>>()).extend_from_slice(bytes);
    }
    size as i64
}
// SAFETY: `ctx` is the slice still to be read, and `buffer` has room for `size` bytes.
unsafe extern "C" fn stream_read(
    stream: *const clap_istream,
    buffer: *mut c_void,
    size: u64,
) -> i64 {
    unsafe {
        let left = &mut *(*stream).ctx.cast::<&[u8]>();
        let count = left.len().min(size as usize);
        buffer
            .cast::<u8>()
            .copy_from_nonoverlapping(left.as_ptr(), count);
        *left = &left[count..];
        count as i64
    }
}

// ---- Parameters ----

struct Value {
    id: u32,
    minimum: f64,
    maximum: f64,
    bits: AtomicU64,
    /// Set by the app and not yet passed to the plugin.
    is_pending: AtomicBool,
}

struct Values {
    values: Vec<Value>,
    any_pending: AtomicBool,
    changed_by_plugin: AtomicBool,
}

impl Values {
    fn changed_by_plugin(&self, id: u32, value: f64) {
        if let Some(parameter) = self.values.iter().find(|p| p.id == id) {
            parameter.bits.store(value.to_bits(), Ordering::Release);
            self.changed_by_plugin.store(true, Ordering::Release);
        }
    }

    fn take_pending(&self, events: &mut Vec<InputEvent>) {
        if !self.any_pending.swap(false, Ordering::AcqRel) {
            return;
        }
        for value in &self.values {
            if events.len() == MAX_EVENTS - EVENTS_KEPT_FOR_ENDS {
                self.any_pending.store(true, Ordering::Release);
                return;
            }
            if value.is_pending.swap(false, Ordering::AcqRel) {
                events.push(InputEvent {
                    parameter: clap_event_param_value {
                        header: header::<clap_event_param_value>(0, CLAP_EVENT_PARAM_VALUE),
                        param_id: value.id,
                        // Always allowed, and it cannot become stale as a kept one can.
                        cookie: std::ptr::null_mut(),
                        note_id: -1,
                        port_index: -1,
                        channel: -1,
                        key: -1,
                        value: f64::from_bits(value.bits.load(Ordering::Acquire)),
                    },
                });
            }
        }
    }
}

// ---- Ports ----

/// The audio of every port in one direction. Only the first port is connected.
#[derive(Default)]
struct Ports {
    channels: Vec<Vec<f32>>,
    pointers: Vec<*mut f32>,
    buffers: Vec<clap_audio_buffer>,
    main_channels: usize,
}

impl Ports {
    fn new(channel_counts: &[u32], frames: usize) -> Self {
        let total = channel_counts.iter().sum::<u32>() as usize;
        let mut ports = Self {
            channels: vec![vec![0.0; frames]; total],
            main_channels: channel_counts.first().map_or(0, |count| *count as usize),
            ..Self::default()
        };
        ports.pointers = ports.channels.iter_mut().map(Vec::as_mut_ptr).collect();
        let mut first = 0;
        for count in channel_counts {
            ports.buffers.push(clap_audio_buffer {
                // Within `pointers`, or just past its end for a port without channels.
                data32: ports.pointers.as_mut_ptr().wrapping_add(first),
                data64: std::ptr::null_mut(),
                channel_count: *count,
                latency: 0,
                constant_mask: 0,
            });
            first += *count as usize;
        }
        ports
    }

    fn main(&mut self) -> &mut [Vec<f32>] {
        &mut self.channels[..self.main_channels]
    }
}

// ---- The plugin ----

/// What `process` changes. Nothing else touches it while `process` can run.
struct Audio {
    dialects: clap_note_dialect,
    preferred_dialect: clap_note_dialect,
    inputs: Ports,
    outputs: Ports,
    events: Vec<InputEvent>,
    max_frames: usize,
    is_processing: bool,
    steady_time: i64,
}

impl Audio {
    fn add_message(&mut self, message: &MidiInput, frames: u32) {
        let [status, first, second] = message.bytes;
        let kind = status & STATUS_MASK;
        let is_start = kind == NOTE_ON && second > 0;
        let is_note = kind == NOTE_ON || kind == NOTE_OFF;
        let limit = if is_note && !is_start {
            MAX_EVENTS
        } else {
            MAX_EVENTS - EVENTS_KEPT_FOR_ENDS
        };
        if self.events.len() >= limit {
            return;
        }
        let time = message.frame.min(frames - 1);
        let takes_midi = self.dialects & CLAP_NOTE_DIALECT_MIDI != 0;
        let takes_notes = self.dialects & CLAP_NOTE_DIALECT_CLAP != 0;
        let prefers_midi = self.preferred_dialect == CLAP_NOTE_DIALECT_MIDI;
        if is_note && takes_notes && !(takes_midi && prefers_midi) {
            let kind = if is_start {
                CLAP_EVENT_NOTE_ON
            } else {
                CLAP_EVENT_NOTE_OFF
            };
            self.events.push(InputEvent {
                note: clap_event_note {
                    header: header::<clap_event_note>(time, kind),
                    note_id: -1,
                    port_index: 0,
                    channel: (status & CHANNEL_MASK).into(),
                    key: first.into(),
                    velocity: f64::from(second) / 127.0,
                },
            });
        } else if takes_midi {
            self.events.push(InputEvent {
                midi: clap_event_midi {
                    header: header::<clap_event_midi>(time, CLAP_EVENT_MIDI),
                    port_index: 0,
                    data: message.bytes,
                },
            });
        }
    }
}

/// The audio thread may call `process`, `value` and `set_value`, and the main
/// thread everything else. The caller keeps `process` away from `activate`,
/// `deactivate` and `pass_on_values`, and does not call it while the plugin is
/// inactive, as `pump` and `save_state` use `Audio` then. All take `&self`, as both threads use the
/// plugin at once.
pub struct ClapPlugin {
    plugin: *const clap_plugin,
    // After `plugin`, as it must outlive it. `Drop` destroys the plugin first.
    host: Box<Host>,
    params: Option<&'static clap_plugin_params>,
    state: Option<&'static clap_plugin_state>,
    gui: Option<&'static clap_plugin_gui>,
    latency: Option<&'static clap_plugin_latency>,
    timers: Option<&'static clap_plugin_timer_support>,
    fds: Option<&'static clap_plugin_posix_fd_support>,
    parameters: Vec<Parameter>,
    values: Values,
    audio: UnsafeCell<Audio>,
    is_active: Cell<bool>,
    is_editor_open: Cell<bool>,
}

impl ClapPlugin {
    pub fn open(path: &Path, id: &str) -> Result<Box<Self>, String> {
        Self::create(library(path)?.factory, id)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    fn create(factory: &'static clap_plugin_factory, id: &str) -> Result<Box<Self>, String> {
        let id = CString::new(id).map_err(|error| error.to_string())?;
        let host = Host::new();
        let create = factory
            .create_plugin
            .ok_or("the file cannot create plugins")?;
        // SAFETY: the host is boxed, so its address holds for the plugin's life.
        let plugin = unsafe { create(factory, &host.host, id.as_ptr()) };
        if plugin.is_null() {
            return Err(format!("the file has no plugin {id:?}"));
        }
        // SAFETY: `plugin` is valid until it is destroyed, here or in `Drop`.
        unsafe {
            if !(*plugin).init.is_some_and(|init| init(plugin)) {
                if let Some(destroy) = (*plugin).destroy {
                    destroy(plugin);
                }
                return Err("the plugin failed to start".into());
            }
        }
        let mut opened = Box::new(Self {
            plugin,
            host,
            params: extension(plugin, CLAP_EXT_PARAMS),
            state: extension(plugin, CLAP_EXT_STATE),
            gui: extension(plugin, CLAP_EXT_GUI),
            latency: extension(plugin, CLAP_EXT_LATENCY),
            timers: extension(plugin, CLAP_EXT_TIMER_SUPPORT),
            fds: extension(plugin, CLAP_EXT_POSIX_FD_SUPPORT),
            parameters: Vec::new(),
            values: Values {
                values: Vec::new(),
                any_pending: AtomicBool::new(false),
                changed_by_plugin: AtomicBool::new(false),
            },
            audio: UnsafeCell::new(Audio {
                dialects: 0,
                preferred_dialect: 0,
                inputs: Ports::default(),
                outputs: Ports::default(),
                events: Vec::with_capacity(MAX_EVENTS),
                max_frames: 0,
                is_processing: false,
                steady_time: 0,
            }),
            is_active: Cell::new(false),
            is_editor_open: Cell::new(false),
        });
        opened.read_parameters();
        Ok(opened)
    }

    fn read_parameters(&mut self) {
        let Some(params) = self.params else { return };
        // SAFETY: the plugin exists, this is the main thread, and `info` is
        // plain data for which zero is valid.
        unsafe {
            let count = params.count.map_or(0, |count| count(self.plugin));
            for index in 0..count {
                let mut info: clap_param_info = std::mem::zeroed();
                let get = params.get_info;
                if !get.is_some_and(|get| get(self.plugin, index, &mut info)) {
                    continue;
                }
                self.parameters.push(Parameter {
                    id: info.id,
                    name: field_text(&info.name),
                    minimum: info.min_value,
                    maximum: info.max_value,
                    default: info.default_value,
                    is_stepped: info.flags & CLAP_PARAM_IS_STEPPED != 0,
                    is_automatable: info.flags & CLAP_PARAM_IS_AUTOMATABLE != 0,
                });
                self.values.values.push(Value {
                    id: info.id,
                    minimum: info.min_value,
                    maximum: info.max_value,
                    bits: AtomicU64::new(info.default_value.to_bits()),
                    is_pending: AtomicBool::new(false),
                });
            }
        }
        self.read_values();
    }

    fn read_values(&self) {
        let Some(get) = self.params.and_then(|params| params.get_value) else {
            return;
        };
        for parameter in &self.values.values {
            let mut value = 0.0;
            // SAFETY: the plugin exists and this is the main thread.
            let is_known = unsafe { get(self.plugin, parameter.id, &mut value) };
            if is_known && !parameter.is_pending.load(Ordering::Acquire) {
                parameter.bits.store(value.to_bits(), Ordering::Release);
            }
        }
    }

    pub fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    /// The last value known, from 0 to `parameters().len()`. For any thread.
    pub fn value(&self, index: usize) -> f64 {
        let value = self.values.values.get(index);
        value.map_or(0.0, |v| f64::from_bits(v.bits.load(Ordering::Acquire)))
    }

    /// Sets a value at the start of the next block. For any thread.
    pub fn set_value(&self, index: usize, value: f64) {
        if let Some(parameter) = self.values.values.get(index)
            && value.is_finite()
        {
            // Not `clamp`, which panics if a plugin gives its limits the wrong way round.
            let value = value.min(parameter.maximum).max(parameter.minimum);
            parameter.bits.store(value.to_bits(), Ordering::Release);
            parameter.is_pending.store(true, Ordering::Release);
            self.values.any_pending.store(true, Ordering::Release);
        }
    }

    pub fn value_text(&self, index: usize, value: f64) -> String {
        let mut buffer = [0 as c_char; MAX_TEXT];
        let format = self.params.and_then(|params| params.value_to_text);
        let id = self.parameters.get(index).map(|parameter| parameter.id);
        if let (Some(format), Some(id)) = (format, id) {
            // SAFETY: the plugin exists and the buffer has the size given.
            let is_written =
                unsafe { format(self.plugin, id, value, buffer.as_mut_ptr(), MAX_TEXT as u32) };
            if is_written {
                return field_text(&buffer);
            }
        }
        format!("{value:.2}")
    }

    /// The channels of the main input and output.
    pub fn main_channels(&self) -> (u32, u32) {
        let first = |is_input| self.audio_ports(is_input).first().copied().unwrap_or(0);
        (first(true), first(false))
    }

    fn audio_ports(&self, is_input: bool) -> Vec<u32> {
        let ports = extension::<clap_plugin_audio_ports>(self.plugin, CLAP_EXT_AUDIO_PORTS);
        let Some(ports) = ports else {
            return Vec::new();
        };
        // SAFETY: the plugin exists, this is the main thread, and `info` is
        // plain data for which zero is valid.
        unsafe {
            let count = ports.count.map_or(0, |count| count(self.plugin, is_input));
            (0..count)
                .map(|index| {
                    let mut info: clap_audio_port_info = std::mem::zeroed();
                    let get = ports.get;
                    let is_known =
                        get.is_some_and(|get| get(self.plugin, index, is_input, &mut info));
                    if is_known { info.channel_count } else { 0 }
                })
                .collect()
        }
    }

    fn note_dialects(&self) -> (clap_note_dialect, clap_note_dialect) {
        let ports = extension::<clap_plugin_note_ports>(self.plugin, CLAP_EXT_NOTE_PORTS);
        if let Some(get) = ports.and_then(|ports| ports.get) {
            // SAFETY: as in `audio_ports`.
            unsafe {
                let mut info: clap_note_port_info = std::mem::zeroed();
                if get(self.plugin, 0, true, &mut info) {
                    return (info.supported_dialects, info.preferred_dialect);
                }
            }
        }
        (0, 0)
    }

    /// The caller has the right to `Audio`: it runs `process`, or keeps it away.
    #[allow(
        clippy::mut_from_ref,
        reason = "each caller says why it is the only one"
    )]
    unsafe fn audio(&self) -> &mut Audio {
        unsafe { &mut *self.audio.get() }
    }

    pub fn activate(&self, sample_rate: f64, max_frames: u32) -> Result<(), String> {
        self.deactivate();
        // SAFETY: `process` is kept away.
        let audio = unsafe { self.audio() };
        (audio.dialects, audio.preferred_dialect) = self.note_dialects();
        audio.max_frames = max_frames as usize;
        audio.inputs = Ports::new(&self.audio_ports(true), audio.max_frames);
        audio.outputs = Ports::new(&self.audio_ports(false), audio.max_frames);
        // SAFETY: the plugin exists, is not active, and this is the main thread.
        self.is_active.set(unsafe {
            let activate = (*self.plugin).activate;
            activate.is_some_and(|activate| activate(self.plugin, sample_rate, 1, max_frames))
        });
        self.is_active
            .get()
            .then_some(())
            .ok_or_else(|| "the plugin failed to activate".into())
    }

    pub fn deactivate(&self) {
        // SAFETY: the plugin exists. With the audio thread kept away, this
        // thread stands in for it, as CLAP allows.
        unsafe {
            if std::mem::take(&mut self.audio().is_processing) {
                self.host
                    .audio_thread
                    .store(this_thread(), Ordering::Release);
                if let Some(stop) = (*self.plugin).stop_processing {
                    stop(self.plugin);
                }
            }
            self.host.audio_thread.store(0, Ordering::Release);
            if self.is_active.take()
                && let Some(deactivate) = (*self.plugin).deactivate
            {
                deactivate(self.plugin);
            }
        }
    }

    pub fn latency(&self) -> u32 {
        let get = self.latency.and_then(|latency| latency.get);
        // SAFETY: the plugin exists and this is the main thread.
        get.map_or(0, |get| unsafe { get(self.plugin) })
    }

    /// Replaces the audio in `channels` with the plugin's output, or with silence
    /// if it cannot run. `midi` is in order of time.
    pub fn process(&self, channels: &mut [&mut [f32]], midi: &[MidiInput], at: Transport) {
        // SAFETY: this is `process`, and it runs on one thread at a time.
        let audio = unsafe { self.audio() };
        let frames = channels.first().map_or(0, |channel| channel.len());
        self.host
            .audio_thread
            .store(this_thread(), Ordering::Release);
        let is_ready = frames > 0 && frames <= audio.max_frames && self.start(audio);
        if let ([mono], [left, right], true) = (audio.inputs.main(), &*channels, is_ready) {
            for (mono, (left, right)) in mono.iter_mut().zip(left.iter().zip(right.iter())) {
                *mono = (left + right) / 2.0;
            }
        } else {
            for (index, input) in audio.inputs.main().iter_mut().enumerate() {
                match channels.get(index) {
                    Some(channel) if is_ready => input[..frames].copy_from_slice(channel),
                    _ => input.fill(0.0),
                }
            }
        }
        let has_output = is_ready && self.run(audio, frames as u32, midi, at);
        let outputs: &[Vec<f32>] = audio.outputs.main();
        for (index, channel) in channels.iter_mut().enumerate() {
            // A mono plugin plays on every channel.
            let output = outputs.get(index).or(match outputs {
                [mono] => Some(mono),
                _ => None,
            });
            match output {
                Some(output) if has_output => channel.copy_from_slice(&output[..channel.len()]),
                _ => channel.fill(0.0),
            }
        }
    }

    fn start(&self, audio: &mut Audio) -> bool {
        if self.is_active.get() && !audio.is_processing {
            // SAFETY: the plugin is active and this is the audio thread.
            audio.is_processing = unsafe {
                let start = (*self.plugin).start_processing;
                start.is_none_or(|start| start(self.plugin))
            };
        }
        audio.is_processing
    }

    fn run(&self, audio: &mut Audio, frames: u32, midi: &[MidiInput], at: Transport) -> bool {
        audio.events.clear();
        self.values.take_pending(&mut audio.events);
        for message in midi {
            audio.add_message(message, frames);
        }
        let playing = if at.is_playing {
            CLAP_TRANSPORT_IS_PLAYING
        } else {
            0
        };
        // SAFETY: plain data for which zero is valid.
        let mut transport: clap_event_transport = unsafe { std::mem::zeroed() };
        transport.header = header::<clap_event_transport>(0, CLAP_EVENT_TRANSPORT);
        transport.flags = CLAP_TRANSPORT_HAS_TEMPO | CLAP_TRANSPORT_HAS_BEATS_TIMELINE | playing;
        transport.tempo = at.tempo;
        transport.song_pos_beats = (at.beats * CLAP_BEATTIME_FACTOR as f64) as i64;
        for output in &mut audio.outputs.channels {
            output.fill(0.0);
        }
        let in_events = input_list(&audio.events);
        let out_events = output_list(&self.values);
        let process = clap_process {
            steady_time: audio.steady_time,
            frames_count: frames,
            transport: &transport,
            audio_inputs: audio.inputs.buffers.as_ptr(),
            audio_outputs: audio.outputs.buffers.as_mut_ptr(),
            audio_inputs_count: audio.inputs.buffers.len() as u32,
            audio_outputs_count: audio.outputs.buffers.len() as u32,
            in_events: &in_events,
            out_events: &out_events,
        };
        audio.steady_time += i64::from(frames);
        // SAFETY: the plugin is processing, and everything `process` points to
        // outlives the call. The buffers hold at least `frames` frames.
        unsafe {
            let run = (*self.plugin).process;
            run.is_some_and(|run| run(self.plugin, &process) != CLAP_PROCESS_ERROR)
        }
    }

    /// Does what the plugin asked for on the main thread. Call it often.
    pub fn pump(&self) -> Requests {
        // SAFETY, for every call below: the plugin exists and this is the main
        // thread. No lock is held, as the plugin may call the host back.
        if self.host.callback.swap(false, Ordering::AcqRel)
            && let Some(run) = unsafe { (*self.plugin).on_main_thread }
        {
            unsafe { run(self.plugin) };
        }
        self.run_timers();
        #[cfg(unix)]
        self.run_watched();
        let wants_flush = self.host.flush.swap(false, Ordering::AcqRel)
            || self.values.any_pending.load(Ordering::Acquire);
        // While the plugin is active, its next block passes the values on.
        if wants_flush && !self.is_active.get() {
            self.flush();
        }
        let rescan = self.host.values_changed.swap(false, Ordering::AcqRel);
        if rescan {
            self.read_values();
        }
        let changed = self.values.changed_by_plugin.swap(false, Ordering::AcqRel);
        let (width, height) = lock(&self.host.wanted_size).take().unwrap_or((0, 0));
        Requests {
            restart: self.host.restart.swap(false, Ordering::AcqRel),
            values_changed: rescan || changed,
            latency_changed: self.host.latency_changed.swap(false, Ordering::AcqRel),
            editor_closed: self.host.editor_closed.swap(false, Ordering::AcqRel),
            width,
            height,
        }
    }

    fn run_timers(&self) {
        let Some(on_timer) = self.timers.and_then(|timers| timers.on_timer) else {
            return;
        };
        let now = Instant::now();
        let mut due = Vec::new();
        for timer in lock(&self.host.timers).iter_mut() {
            if timer.due <= now {
                timer.due = now + timer.period;
                due.push(timer.id);
            }
        }
        for id in due {
            // One callback may remove the timer of the next.
            if lock(&self.host.timers).iter().any(|timer| timer.id == id) {
                unsafe { on_timer(self.plugin, id) };
            }
        }
    }

    #[cfg(unix)]
    fn run_watched(&self) {
        let Some(on_fd) = self.fds.and_then(|fds| fds.on_fd) else {
            return;
        };
        let mut polled: Vec<libc::pollfd> = lock(&self.host.watched)
            .iter()
            .map(|entry| {
                let wants = |flag, event| if entry.flags & flag != 0 { event } else { 0 };
                libc::pollfd {
                    fd: entry.fd,
                    events: wants(CLAP_POSIX_FD_READ, libc::POLLIN)
                        | wants(CLAP_POSIX_FD_WRITE, libc::POLLOUT),
                    revents: 0,
                }
            })
            .collect();
        if polled.is_empty() {
            return;
        }
        // SAFETY: the pointer and count describe `polled`, and a timeout of 0 returns at once.
        unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, 0) };
        for entry in polled {
            let has = |event, flag| if entry.revents & event != 0 { flag } else { 0 };
            let flags = has(libc::POLLIN, CLAP_POSIX_FD_READ)
                | has(libc::POLLOUT, CLAP_POSIX_FD_WRITE)
                | has(libc::POLLERR | libc::POLLHUP, CLAP_POSIX_FD_ERROR);
            let is_watched = |fd| lock(&self.host.watched).iter().any(|entry| entry.fd == fd);
            if flags != 0 && is_watched(entry.fd) {
                unsafe { on_fd(self.plugin, entry.fd, flags) };
            }
        }
    }

    /// Passes on the values that wait for the next block, which may not come.
    pub fn pass_on_values(&self) {
        if self.values.any_pending.load(Ordering::Acquire) {
            self.flush();
        }
    }

    fn flush(&self) {
        if let Some(flush) = self.params.and_then(|params| params.flush) {
            // SAFETY: `process` is kept away, or cannot run as the plugin is not active.
            let audio = unsafe { self.audio() };
            audio.events.clear();
            self.values.take_pending(&mut audio.events);
            let (input, output) = (input_list(&audio.events), output_list(&self.values));
            let is_active = self.is_active.get();
            if is_active {
                // An active plugin wants this on the audio thread, which this
                // thread stands in for.
                self.host
                    .audio_thread
                    .store(this_thread(), Ordering::Release);
            }
            // SAFETY: this is the thread to flush on, and the lists outlive the call.
            unsafe { flush(self.plugin, &input, &output) };
            if is_active {
                self.host.audio_thread.store(0, Ordering::Release);
            }
        }
    }

    /// Returns nothing if the plugin fails, and no bytes if it has no state.
    /// Call `pass_on_values` first while the plugin is active.
    pub fn save_state(&self) -> Option<Vec<u8>> {
        if !self.is_active.get() {
            self.flush();
        }
        let Some(save) = self.state.and_then(|state| state.save) else {
            return Some(Vec::new());
        };
        let mut bytes = Vec::new();
        let stream = clap_ostream {
            ctx: std::ptr::from_mut(&mut bytes).cast(),
            write: Some(stream_write),
        };
        // SAFETY: the stream and `bytes` outlive the call.
        unsafe { save(self.plugin, &stream) }.then_some(bytes)
    }

    pub fn load_state(&self, bytes: &[u8]) -> bool {
        let Some(load) = self.state.and_then(|state| state.load) else {
            return false;
        };
        let mut left = bytes;
        let stream = clap_istream {
            ctx: std::ptr::from_mut(&mut left).cast(),
            read: Some(stream_read),
        };
        // Values set before are replaced by the state.
        self.values.any_pending.store(false, Ordering::Release);
        for value in &self.values.values {
            value.is_pending.store(false, Ordering::Release);
        }
        // SAFETY: the stream and `left` outlive the call.
        let is_loaded = unsafe { load(self.plugin, &stream) };
        self.read_values();
        is_loaded
    }

    // ---- Editor ----

    fn window_api() -> &'static CStr {
        if cfg!(target_os = "macos") {
            CLAP_WINDOW_API_COCOA
        } else if cfg!(windows) {
            CLAP_WINDOW_API_WIN32
        } else {
            CLAP_WINDOW_API_X11
        }
    }

    pub fn has_editor(&self) -> bool {
        let supported = self.gui.and_then(|gui| gui.is_api_supported);
        // SAFETY: the plugin exists and this is the main thread.
        supported.is_some_and(|is| unsafe { is(self.plugin, Self::window_api().as_ptr(), false) })
    }

    /// Opens the editor inside a window of the app and returns its size.
    pub fn open_editor(&self, parent: usize) -> Option<(u32, u32)> {
        let gui = self
            .gui
            .filter(|_| self.has_editor() && !self.is_editor_open.get())?;
        let api = Self::window_api().as_ptr();
        let window = clap_window {
            api,
            specific: clap_window_handle {
                ptr: parent as *mut c_void,
            },
        };
        let (mut width, mut height) = (0, 0);
        // SAFETY: the plugin exists, this is the main thread, and `parent` is a
        // window of the kind that `api` names.
        unsafe {
            if !gui.create?(self.plugin, api, false) {
                return None;
            }
            self.is_editor_open.set(true);
            let is_ready = gui.set_parent.is_some_and(|set| set(self.plugin, &window))
                && gui
                    .get_size
                    .is_some_and(|get| get(self.plugin, &mut width, &mut height));
            if !is_ready {
                self.close_editor();
                return None;
            }
            // Editors that show themselves when parented may refuse this.
            if let Some(show) = gui.show {
                show(self.plugin);
            }
        }
        Some((width, height))
    }

    pub fn can_resize_editor(&self) -> bool {
        let can = self.gui.and_then(|gui| gui.can_resize);
        // SAFETY: the plugin exists and this is the main thread.
        self.is_editor_open.get() && can.is_some_and(|can| unsafe { can(self.plugin) })
    }

    /// Resizes the editor and returns the size it took.
    pub fn resize_editor(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        let gui = self.gui.filter(|_| self.is_editor_open.get())?;
        let (mut width, mut height) = (width, height);
        // SAFETY: the editor is open and this is the main thread.
        unsafe {
            if let Some(adjust) = gui.adjust_size {
                adjust(self.plugin, &mut width, &mut height);
            }
            gui.set_size?(self.plugin, width, height).then_some((width, height))
        }
    }

    pub fn close_editor(&self) {
        if self.is_editor_open.take()
            && let Some(destroy) = self.gui.and_then(|gui| gui.destroy)
        {
            // SAFETY: the editor is open and this is the main thread.
            unsafe { destroy(self.plugin) };
        }
    }
}

impl Drop for ClapPlugin {
    fn drop(&mut self) {
        self.close_editor();
        self.deactivate();
        // SAFETY: the plugin is inactive and is not used again.
        unsafe {
            if let Some(destroy) = (*self.plugin).destroy {
                destroy(self.plugin);
            }
        }
    }
}

/// Asks a plugin for an extension. `T` must be the structure that `id` names.
fn extension<T>(plugin: *const clap_plugin, id: &CStr) -> Option<&'static T> {
    // SAFETY: the plugin exists, and its extensions are static data in a library
    // that is never unloaded.
    unsafe {
        let get = (*plugin).get_extension?;
        get(plugin, id.as_ptr()).cast::<T>().as_ref()
    }
}

#[cfg(test)]
#[path = "clap_host_tests.rs"]
mod tests;
