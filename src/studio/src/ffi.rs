//! The C interface. `StudioBindings.h` declares the same.
#![allow(
    clippy::missing_safety_doc,
    reason = "each function says what it needs in its own words"
)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;
use std::ptr;

use crate::Description;
use crate::binding::Binding;
use crate::binding_runner::{Action, Block, Midi, Place, Runner, Standing, runner};
use crate::check::{Host, check};
use crate::command;
use crate::git::{bytes_of, text_of};
use crate::process::Process;
use crate::recorder::Recorder;

/// A text that is the caller's to give back to `studio_text_free`.
#[repr(C)]
pub struct StudioText {
    pub is_error: bool,
    pub text: *mut c_char,
}

fn give_text(answer: Result<String, String>) -> StudioText {
    let is_error = answer.is_err();
    // C's text ends at the first 0. YAML may hold one.
    let text = answer.unwrap_or_else(|reason| reason).replace('\0', "\\0");
    // A name that is no text goes back as it came.
    let text = bytes_of(&text);
    StudioText {
        is_error,
        text: CString::new(text).unwrap_or_default().into_raw(),
    }
}

fn read(folder: &CStr) -> Result<String, String> {
    let folder = folder
        .to_str()
        .map_err(|_| "The studio's path is not UTF-8 text.".to_owned())?;
    let studio = Description::read(Path::new(folder))?;
    Ok(serde_json::json!(studio).to_string())
}

/// Reads the studio in `folder`, a path ending in 0: its description as JSON, or why
/// it is refused.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_read(folder: *const c_char) -> StudioText {
    give_text(read(unsafe { CStr::from_ptr(folder) }))
}

/// Gives back the text of an answer, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_text_free(text: *mut c_char) {
    drop(unsafe { CString::from_raw(text) });
}

/// Is given each line a program prints, and then null once. The text is the caller's
/// for the length of the call, which comes from a thread of its own.
pub type HearLine = unsafe extern "C" fn(context: *mut c_void, line: *const c_char);

/// Lets the thread that reads have the host's pointer.
struct Hearer {
    hear: HearLine,
    context: *mut c_void,
}

// SAFETY: `studio_process_start` asks for a context that may be used on another thread.
unsafe impl Send for Hearer {}

impl Hearer {
    fn give(&self, line: Option<&str>) {
        // No line of JSON holds a 0, and C's text would end there.
        let text = line.map(|line| CString::new(line.replace('\0', "")).unwrap_or_default());
        let line = text.as_ref().map_or(ptr::null(), |text| text.as_ptr());
        unsafe { (self.hear)(self.context, line) };
    }
}

/// Starts `program` with a file and one argument for it. Null if it cannot be started; `refusal` then
/// holds why. `context` must be usable on another thread until `studio_process_end`
/// has returned. The texts end in 0 and are UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_process_start(
    program: *const c_char,
    file: *const c_char,
    argument: *const c_char,
    hear: HearLine,
    context: *mut c_void,
    refusal: *mut StudioText,
) -> *mut Process {
    let text = |text| unsafe { CStr::from_ptr(text) }.to_string_lossy();
    let hearer = Hearer { hear, context };
    let arguments = [&*text(file), &*text(argument)];
    let started = Process::start(&text(program), &arguments, move |line| hearer.give(line));
    match started {
        Ok(process) => Box::into_raw(Box::new(process)),
        Err(reason) => {
            unsafe { *refusal = give_text(Err(reason)) };
            ptr::null_mut()
        }
    }
}

/// Hands over a line without waiting. False if the program has ended or is far behind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_process_send(process: *const Process, line: *const c_char) -> bool {
    unsafe { (*process).send(&CStr::from_ptr(line).to_string_lossy()) }
}

/// Ends the program, and waits until nothing more is heard from it. Not to be called
/// from `hear`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_process_end(process: *mut Process) {
    drop(unsafe { Box::from_raw(process) });
}

/// Records the studio in `folder`, a path ending in 0, as it is now, and what changes from
/// then on. Never null: without git it says so in its notices.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_recorder_start(folder: *const c_char) -> *mut Recorder {
    let folder = unsafe { CStr::from_ptr(folder) }.to_string_lossy();
    Box::into_raw(Box::new(Recorder::start(Path::new(&*folder))))
}

/// Records what has changed, without waiting.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_recorder_record(recorder: *const Recorder) {
    unsafe { (*recorder).record() };
}

/// Makes a version with a message, which may be empty, without waiting.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_recorder_save(recorder: *const Recorder, message: *const c_char) {
    unsafe { (*recorder).save(&CStr::from_ptr(message).to_string_lossy()) };
}

/// What there is to tell since the last call, as a list in JSON. Null if there is nothing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_recorder_notices(recorder: *const Recorder) -> *mut c_char {
    let notices = unsafe { (*recorder).take_notices() };
    if notices.is_empty() {
        return ptr::null_mut();
    }
    give_text(Ok(serde_json::json!(notices).to_string())).text
}

/// Waits until all that was asked for is recorded, and ends.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_recorder_end(recorder: *mut Recorder) {
    drop(unsafe { Box::from_raw(recorder) });
}

/// Does what was asked for in a terminal: what to print, or why it was not done. The text is
/// null if the words are none of the commands that `studio_command_usage` lists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_command(words: *const *const c_char, count: usize) -> StudioText {
    let words = unsafe { slice(words, count) };
    let words: Vec<_> = words
        .iter()
        .map(|word| text_of(unsafe { CStr::from_ptr(*word) }.to_bytes()))
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    command::run(&words).map_or(
        StudioText {
            is_error: true,
            text: ptr::null_mut(),
        },
        give_text,
    )
}

/// Looks for what a studio needs and changes nothing: a line for each need, as an error if
/// one is missing. `folder` is a studio, or null for none. `audio` names the outputs there are.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_check(
    folder: *const c_char,
    node: *const c_char,
    runtime: *const c_char,
    audio: *const *const c_char,
    count: usize,
) -> StudioText {
    let text = |text| unsafe { CStr::from_ptr(text) }.to_string_lossy();
    let folder = (!folder.is_null()).then(|| text(folder));
    let audio: Vec<_> = unsafe { slice(audio, count) }
        .iter()
        .map(|name| text(*name))
        .collect();
    let audio: Vec<&str> = audio.iter().map(|name| &**name).collect();
    let (node, runtime) = (text(node), text(runtime));
    let host = Host {
        git: "git",
        node: &node,
        runtime: Path::new(&*runtime),
        audio: &audio,
    };
    let report = check(folder.as_deref().map(Path::new), &host);
    StudioText {
        is_error: !report.is_complete,
        ..give_text(Ok(report.text))
    }
}

/// The commands, a line for each.
#[unsafe(no_mangle)]
pub extern "C" fn studio_command_usage() -> StudioText {
    give_text(Ok(command::USAGE.to_owned()))
}

/// Bindings that play. The halves are reached apart and never through a reference to the
/// whole, as two threads use them at once.
pub struct StudioBindings {
    standing: Standing,
    runner: Runner,
}

/// Makes `bindings`, a list as `studio_read` gives it, ready to play, with one of `places`
/// for each. A binding that `old` has too goes on from how it stands there. `old` may be
/// null, and may play meanwhile. Null if the list is none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_bindings_create(
    bindings: *const c_char,
    places: *const Place,
    count: usize,
    old: *const StudioBindings,
) -> *mut StudioBindings {
    let text = unsafe { CStr::from_ptr(bindings) }.to_bytes();
    let bindings: Vec<Binding> = match serde_json::from_slice(text) {
        Ok(bindings) => bindings,
        Err(_) => return ptr::null_mut(),
    };
    let places = unsafe { slice(places, count) };
    // SAFETY: the audio thread has no reference to this half.
    let old = (!old.is_null()).then(|| unsafe { &(*old).standing });
    let (standing, runner) = runner(bindings, places, old);
    Box::into_raw(Box::new(StudioBindings { standing, runner }))
}

/// Once the audio thread is done with it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_bindings_destroy(bindings: *mut StudioBindings) {
    drop(unsafe { Box::from_raw(bindings) });
}

/// Runs a script of the bindings, by its number, on a value. False if it has none to give.
pub type ShapeValue =
    unsafe extern "C" fn(context: *mut c_void, script: u32, value: *mut f32) -> bool;

/// From the audio thread: marks the messages that are bound, and answers what happens in
/// the block, which stays until the next call. The scripts among the shapings are numbered
/// from 0 in order over all bindings, and `shape` is called with `context` to run one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_bindings_render(
    bindings: *mut StudioBindings,
    midi: *mut Midi,
    count: usize,
    block: Block,
    shape: ShapeValue,
    context: *mut c_void,
    action_count: *mut usize,
) -> *const Action {
    let midi = if count == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(midi, count) }
    };
    let actions = unsafe { &mut (*bindings).runner }.render(midi, block, |script, mut value| {
        unsafe { shape(context, script, &raw mut value) }.then_some(value)
    });
    unsafe { *action_count = actions.len() };
    actions.as_ptr()
}

/// What C gives as a place and a count, where the place may be null for none.
unsafe fn slice<'a, T>(first: *const T, count: usize) -> &'a [T] {
    if count == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(first, count) }
}
