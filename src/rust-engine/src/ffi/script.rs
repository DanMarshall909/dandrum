//! The C interface of scripts that play: what goes wrong in a patch's, and a script that
//! shapes one value.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_char};
use std::ptr::addr_of;
use std::sync::Arc;

use super::DandrumKernelInstrument;
use crate::live_script::LiveScript;
use crate::script::{
    RhaiScriptRuntime, ScriptExecutionContext, ScriptProcessInput, ScriptRuntime,
    ScriptRuntimeLimits,
};
use crate::script_report::ScriptReport;

/// What a shaping script reads from `ctx.controls` and gives with `ctx.control`.
const VALUE: &str = "value";

/// A script that shapes one value. Its halves are reached apart and never through a
/// reference to the whole, as two threads use them at once.
pub struct DandrumScript {
    script: LiveScript,
    report: Arc<ScriptReport>,
}

/// Copies as much as there is room for and a NUL. Answers the length of the copy.
unsafe fn give(text: Option<String>, buffer: *mut c_char, capacity: usize) -> usize {
    let text = text.unwrap_or_default().replace('\0', "");
    if capacity == 0 {
        return 0;
    }
    let length = text.floor_char_boundary(capacity - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), buffer.cast::<u8>(), length);
        buffer.add(length).write(0);
    }
    length
}

/// Copies what went wrong in a script of the patch since the last call into `buffer`, as
/// UTF-8 that ends in NUL. Answers its length, which is 0 if nothing did.
///
/// # Safety
/// `instrument` must be a live kernel instrument and `buffer` hold `capacity` bytes. It may
/// be called while the instrument renders, by one thread at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_take_script_problem(
    instrument: *const DandrumKernelInstrument,
    buffer: *mut c_char,
    capacity: usize,
) -> usize {
    // SAFETY: rendering does not touch this field.
    let reports = unsafe { &*addr_of!((*instrument).script_reports) };
    let told = reports.iter().find_map(|report| report.take());
    unsafe { give(told, buffer, capacity) }
}

/// Makes a script ready to shape values: `process(ctx)` reads `ctx.controls.value` and
/// gives `ctx.control("value", …)`. Null if it cannot be, with the reason in `refusal`.
///
/// # Safety
/// `name` and `source` must be NUL-terminated, and `refusal` hold `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_script_create(
    name: *const c_char,
    source: *const c_char,
    refusal: *mut c_char,
    capacity: usize,
) -> *mut DandrumScript {
    let text = |text| unsafe { CStr::from_ptr(text) }.to_string_lossy();
    let prepared = RhaiScriptRuntime::compile_with_output_ports(
        &text(source),
        ScriptRuntimeLimits::default(),
        Vec::new(),
        vec![VALUE.to_owned()],
    );
    match prepared {
        Ok(runtime) => {
            let script = LiveScript::new(&text(name), runtime);
            let report = script.report();
            Box::into_raw(Box::new(DandrumScript { script, report }))
        }
        Err(error) => {
            unsafe { give(Some(error.to_string()), refusal, capacity) };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `script` must be from `dandrum_script_create`, and nothing may use it any more.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_script_destroy(script: *mut DandrumScript) {
    drop(unsafe { Box::from_raw(script) });
}

/// Shapes a value, on the audio thread. False if the script gave none or failed.
///
/// # Safety
/// `script` must be live, and `value` readable and writable. One thread may call it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_script_shape(script: *mut DandrumScript, value: *mut f32) -> bool {
    let (script, value) = unsafe { (&mut (*script).script, &mut *value) };
    let mut shaped = None;
    script.run(&mut |runtime, state| {
        let controls = BTreeMap::from([(VALUE.to_owned(), *value)]);
        let context = ScriptExecutionContext::new(0);
        let input = ScriptProcessInput::new(Vec::new(), controls, context, state.clone());
        let output = runtime.process(input)?;
        *state = output.state;
        shaped = output.controls.get(VALUE).copied();
        Ok(())
    });
    let Some(shaped) = shaped.filter(|shaped| shaped.is_finite()) else {
        return false;
    };
    *value = shaped;
    true
}

/// As `dandrum_kernel_take_script_problem`, of a script that shapes.
///
/// # Safety
/// `script` must be live and `buffer` hold `capacity` bytes. It may be called while the
/// script shapes, by one thread at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_script_take_problem(
    script: *const DandrumScript,
    buffer: *mut c_char,
    capacity: usize,
) -> usize {
    // SAFETY: shaping does not touch this field.
    let report = unsafe { &*addr_of!((*script).report) };
    unsafe { give(report.take(), buffer, capacity) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_allocator::count_current_thread_allocations;
    use std::ffi::CString;

    const ROOM: usize = 500;

    fn text(length: usize, buffer: &[c_char]) -> String {
        let text = unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_str().unwrap();
        assert_eq!(text.len(), length);
        text.to_owned()
    }

    fn create(body: &str) -> Result<*mut DandrumScript, String> {
        let source = CString::new(format!("fn process(ctx) {{ {body} }}")).unwrap();
        let mut refusal = [0; ROOM];
        let name = c"shapes/square.rhai".as_ptr();
        let script =
            unsafe { dandrum_script_create(name, source.as_ptr(), refusal.as_mut_ptr(), ROOM) };
        if script.is_null() {
            let refusal = unsafe { CStr::from_ptr(refusal.as_ptr()) };
            return Err(refusal.to_str().unwrap().to_owned());
        }
        Ok(script)
    }

    fn shape(script: *mut DandrumScript, mut value: f32) -> Option<f32> {
        unsafe { dandrum_script_shape(script, &raw mut value) }.then_some(value)
    }

    fn problem(script: *const DandrumScript) -> String {
        let mut buffer = [1; ROOM];
        text(
            unsafe { dandrum_script_take_problem(script, buffer.as_mut_ptr(), ROOM) },
            &buffer,
        )
    }

    #[test]
    fn a_script_shapes_a_value_and_takes_no_memory() {
        let script = create(
            "let all = ctx.state_get(`all`) + ctx.controls.value; ctx.state_set(`all`, all);
             ctx.control(`value`, all * all);",
        )
        .unwrap();
        let mut shaped = [None; 2];
        let allocations = count_current_thread_allocations(|| {
            shaped = [shape(script, 0.5), shape(script, 0.5)];
        });
        assert_eq!(
            shaped,
            [Some(0.25), Some(1.0)],
            "it remembers what it was given"
        );
        assert_eq!(allocations, 0);
        assert_eq!(problem(script), "");
        unsafe { dandrum_script_destroy(script) };
    }

    #[test]
    fn a_script_may_give_no_value() {
        for body in ["", "ctx.control(`value`, 0.0 / 0.0);"] {
            let script = create(body).unwrap();
            assert_eq!(shape(script, 0.5), None);
            assert_eq!(problem(script), "");
            unsafe { dandrum_script_destroy(script) };
        }
    }

    #[test]
    fn what_goes_wrong_in_a_script_that_shapes_is_told() {
        let script = create("ctx.control(`other`, 1.0);").unwrap();
        assert_eq!(shape(script, 0.5), None);
        let told = problem(script);
        assert!(
            told.contains("'shapes/square.rhai'") && told.contains("other"),
            "{told}"
        );
        assert_eq!(shape(script, 0.5), None);
        let mut short = [1; 5];
        let length = unsafe { dandrum_script_take_problem(script, short.as_mut_ptr(), 5) };
        assert_eq!(
            text(length, &short),
            "The ",
            "it is cut to the room there is"
        );
        assert_eq!(
            unsafe { dandrum_script_take_problem(script, short.as_mut_ptr(), 0) },
            0
        );
        unsafe { dandrum_script_destroy(script) };
        assert!(create("let;").unwrap_err().contains("line 1"));
    }
}
