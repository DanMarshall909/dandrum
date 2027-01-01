use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr;
use std::sync::Mutex;

use crate::ffi::{
    StudioText, studio_process_end, studio_process_send, studio_process_start, studio_read,
    studio_text_free,
};
use crate::test_folder::TestFolder;

fn read(folder: *const c_char) -> (bool, String) {
    let StudioText { is_error, text } = unsafe { studio_read(folder) };
    let copy = unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned();
    unsafe { studio_text_free(text) };
    (is_error, copy)
}

fn path(folder: &TestFolder) -> CString {
    CString::new(folder.path().to_str().unwrap()).unwrap()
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
