//! The C interface. `StudioBindings.h` declares the same.
#![allow(
    clippy::missing_safety_doc,
    reason = "each function says what it needs in its own words"
)]

use std::ffi::{CStr, CString, c_char};
use std::path::Path;

use crate::Description;

/// A text that is the caller's to give back to `studio_text_free`.
#[repr(C)]
pub struct StudioText {
    pub is_error: bool,
    pub text: *mut c_char,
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
    let answer = read(unsafe { CStr::from_ptr(folder) });
    let is_error = answer.is_err();
    // C's text ends at the first 0. YAML may hold one, and JSON and {:?} escape it.
    let text = answer.unwrap_or_else(|reason| reason).replace('\0', "\\0");
    StudioText {
        is_error,
        text: CString::new(text).unwrap_or_default().into_raw(),
    }
}

/// Gives back the text of an answer, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn studio_text_free(text: *mut c_char) {
    drop(unsafe { CString::from_raw(text) });
}
