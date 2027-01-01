use std::ffi::{CStr, CString, c_char};

use crate::ffi::{StudioText, studio_read, studio_text_free};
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
