use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr;
use std::sync::Mutex;

use crate::binding_runner::{ActionKind, Block, Midi, Place};
use crate::ffi::*;
use crate::test_folder::{TestFolder, git_command};

fn read(folder: *const c_char) -> (bool, String) {
    let StudioText { is_error, text } = unsafe { studio_read(folder) };
    let copy = unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned();
    unsafe { studio_text_free(text) };
    (is_error, copy)
}

fn path(folder: &TestFolder) -> CString {
    CString::new(folder.path().to_str().unwrap()).unwrap()
}

/// Squares a value and notes the number of the script.
unsafe extern "C" fn squared(context: *mut c_void, script: u32, value: *mut f32) -> bool {
    unsafe {
        (*context.cast::<Vec<u32>>()).push(script);
        *value *= *value;
    }
    true
}

#[test]
fn c_is_given_a_studio_as_json() {
    let folder = TestFolder::new();
    let (is_error, text) = read(path(&folder).as_ptr());
    assert!(!is_error, "{text}");
    let studio: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(studio["title"], "Night bus");
    assert_eq!(studio["tracks"][1]["level"], 0.5);
}

#[test]
fn c_is_given_the_reason_for_a_refusal() {
    let folder = TestFolder::new();
    folder.change("name: drums", "name: bass");
    let (is_error, text) = read(path(&folder).as_ptr());
    assert!(is_error && text.contains("two tracks"), "{text}");
}

#[test]
fn a_path_that_is_no_text_is_refused() {
    let (is_error, text) = read(c"\xff".as_ptr());
    assert!(is_error && text.contains("UTF-8"), "{text}");
}

unsafe extern "C" fn keep(context: *mut c_void, line: *const c_char) {
    let heard = unsafe { &*context.cast::<Mutex<Vec<Option<String>>>>() };
    let line = (!line.is_null()).then(|| unsafe { CStr::from_ptr(line) });
    let line = line.map(|line| line.to_str().unwrap().to_owned());
    heard.lock().unwrap().push(line);
}

fn start(
    program: &CStr,
    heard: &Mutex<Vec<Option<String>>>,
) -> Result<*mut crate::process::Process, String> {
    let context = ptr::from_ref(heard).cast_mut().cast();
    let mut refusal = StudioText {
        is_error: false,
        text: ptr::null_mut(),
    };
    let process = unsafe {
        studio_process_start(
            program.as_ptr(),
            c"-".as_ptr(),
            c"-".as_ptr(),
            keep,
            context,
            &raw mut refusal,
        )
    };
    if !process.is_null() {
        return Ok(process);
    }
    assert!(refusal.is_error);
    let reason = unsafe { CStr::from_ptr(refusal.text) }
        .to_str()
        .unwrap()
        .to_owned();
    unsafe { studio_text_free(refusal.text) };
    Err(reason)
}

#[test]
fn c_talks_to_a_program_in_lines() {
    let heard = Mutex::new(Vec::new());
    let process = start(c"cat", &heard).unwrap();
    unsafe {
        assert!(studio_process_send(process, c"one".as_ptr()));
        assert!(studio_process_send(process, c"two".as_ptr()));
        studio_process_end(process);
    }
    let heard = heard.into_inner().unwrap();
    assert_eq!(heard, [Some("one".into()), Some("two".into()), None]);
}

#[test]
fn c_is_told_why_a_program_cannot_start() {
    let reason = start(c"dandrum-no-such-program", &Mutex::default()).unwrap_err();
    assert!(reason.contains("dandrum-no-such-program"), "{reason}");
}

#[test]
fn c_plays_the_bindings_of_a_studio() {
    let folder = TestFolder::new();
    folder.save("shapes/square.rhai", "");
    folder.bind("{ from: { note: 36 }, through: [toggle, { script: shapes/square.rhai }], to: { mute: bass } }");
    let (_, text) = read(path(&folder).as_ptr());
    let studio: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(studio["bindings"][0]["target"]["kind"], "Mute");
    let list = CString::new(studio["bindings"].to_string()).unwrap();
    let place = Place {
        track: 2,
        number: 0,
        minimum: 0.0,
        maximum: 1.0,
    };
    let block = Block {
        frames: 100,
        beat: 0.0,
        beats_per_frame: 0.0,
    };
    let mut ran = Vec::<u32>::new();
    let runs = (&raw mut ran).cast::<c_void>();
    let hit = |bindings, value| unsafe {
        let mut midi = Midi {
            frame: 7,
            bytes: [0x90, 36, 100],
            is_bound: false,
        };
        let mut count = usize::MAX;
        let actions = studio_bindings_render(
            bindings,
            &raw mut midi,
            1,
            block,
            squared,
            runs,
            &raw mut count,
        );
        assert!(midi.is_bound && count == 1);
        let action = *actions;
        assert_eq!(
            (action.kind, action.track, action.frame),
            (ActionKind::Mute, 2, 7)
        );
        assert_eq!(action.value, value);
        studio_bindings_render(
            bindings,
            ptr::null_mut(),
            0,
            block,
            squared,
            runs,
            &raw mut count,
        );
        assert_eq!(count, 0);
        midi.bytes[0] = 0x80;
        studio_bindings_render(
            bindings,
            &raw mut midi,
            1,
            block,
            squared,
            runs,
            &raw mut count,
        );
    };
    unsafe {
        let first = studio_bindings_create(list.as_ptr(), &raw const place, 1, ptr::null());
        hit(first, 1.0);
        let second = studio_bindings_create(list.as_ptr(), &raw const place, 1, first);
        studio_bindings_destroy(first);
        hit(second, 0.0);
        studio_bindings_destroy(second);
        let none = studio_bindings_create(c"[]".as_ptr(), ptr::null(), 0, ptr::null());
        studio_bindings_destroy(none);
        assert!(studio_bindings_create(c"?".as_ptr(), ptr::null(), 0, ptr::null()).is_null());
    }
}

/// A text that C was given, which is given back.
fn take(text: *mut c_char) -> String {
    let copy = unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned();
    unsafe { studio_text_free(text) };
    copy
}

fn command(words: &[&CStr]) -> StudioText {
    let words: Vec<_> = words.iter().map(|word| word.as_ptr()).collect();
    unsafe { studio_command(words.as_ptr(), words.len()) }
}

#[test]
fn c_records_a_studio_and_asks_for_its_versions() {
    let studio = TestFolder::new();
    let made = git_command()
        .args(["init", "--quiet"])
        .current_dir(studio.path())
        .status();
    assert!(made.unwrap().success());
    let folder = path(&studio);
    unsafe {
        let recorder = studio_recorder_start(folder.as_ptr());
        studio_recorder_record(recorder);
        studio_recorder_save(recorder, c"Verse works".as_ptr());
        let mut notices: *mut c_char = ptr::null_mut();
        while notices.is_null() {
            notices = studio_recorder_notices(recorder);
        }
        let told = take(notices);
        assert!(
            told.contains("Saved as ") && told.contains("\"isShown\":false"),
            "{told}"
        );
        studio_recorder_end(recorder);
    }
    let listed = command(&[c"versions", &folder]);
    assert!(!listed.is_error);
    assert!(take(listed.text).contains("Verse works"));
    let refused = command(&[c"restore", &folder, c"lost"]);
    assert!(refused.is_error);
    assert!(take(refused.text).contains("lost"));
}

#[test]
#[cfg(unix)]
fn c_gives_names_that_are_no_text() {
    use std::os::unix::ffi::OsStrExt;
    const ODD: &CStr = c"caf\xe9.wav";
    let studio = TestFolder::new();
    let made = git_command()
        .args(["init", "--quiet"])
        .current_dir(studio.path())
        .status();
    assert!(made.unwrap().success());
    let odd = studio
        .path()
        .join(std::ffi::OsStr::from_bytes(ODD.to_bytes()));
    std::fs::write(&odd, "sound").unwrap();
    let folder = path(&studio);
    let saved = command(&[c"save", &folder, c"Gr\u{f6}\u{df}erer Bass"]);
    let saved = take(saved.text);
    let version = saved
        .split([' ', '\n'])
        .nth(2)
        .unwrap()
        .trim_end_matches('.');
    let version = CString::new(version).unwrap();
    std::fs::remove_file(&odd).unwrap();
    let back = command(&[c"restore", &folder, &version, ODD]);
    assert!(!back.is_error);
    let printed = unsafe { CStr::from_ptr(back.text) }.to_bytes().to_owned();
    unsafe { studio_text_free(back.text) };
    assert!(
        printed.windows(8).any(|part| part == ODD.to_bytes()),
        "the name is printed as it is"
    );
    assert!(odd.exists());
    assert!(!command(&[c"forget", &folder, ODD, ODD]).is_error);
    let listed = take(command(&[c"versions", &folder]).text);
    assert!(listed.contains("Gr\u{f6}\u{df}erer Bass"), "{listed}");
}

#[test]
fn c_is_told_which_commands_there_are() {
    assert!(command(&[c"dance"]).text.is_null());
    let usage = take(studio_command_usage().text);
    for name in [
        "save", "versions", "timeline", "changes", "restore", "note", "forget",
    ] {
        assert!(
            usage.contains(&format!("dandrum-studio {name} <folder>")),
            "{name}"
        );
    }
}

#[test]
fn c_is_told_what_is_missing() {
    let studio = TestFolder::new();
    let folder = path(&studio);
    let audio = [c"Speakers".as_ptr()];
    let check = |folder| unsafe {
        studio_check(
            folder,
            c"no-such-node".as_ptr(),
            c"/nowhere".as_ptr(),
            audio.as_ptr(),
            1,
        )
    };
    for folder in [folder.as_ptr(), ptr::null()] {
        let found = check(folder);
        assert!(found.is_error);
        let text = take(found.text);
        assert!(
            text.contains("no-such-node") && text.contains("Speakers"),
            "{text}"
        );
    }
}
