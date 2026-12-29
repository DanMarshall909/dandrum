//! Opens patch text for a host that takes its ports from the patch itself.
//!
//! Every root audio and control port becomes a host bus of the same name, in
//! declaration order, so a host needs no knowledge of a patch before opening
//! it. Failures keep their diagnostics, and a panic while a patch is read or
//! prepared becomes a failure too: it must not take down the host application.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use super::{
    DandrumKernelInstrument, DandrumKernelStringView, PlanarBusDeclaration,
    build_kernel_instrument, c_path, planar_host_buses,
};
use crate::graph::{PortDirection, SignalType};
use crate::kernel::document::{KernelPatch, load_kernel_patch_str};
use crate::kernel::{ChannelCount, Port};
use crate::patch::RenderSettings;
use crate::preparation;

pub const DIRECTION_INPUT: u32 = 1;
pub const DIRECTION_OUTPUT: u32 = 2;
pub const SIGNAL_AUDIO: u32 = 1;
pub const SIGNAL_CONTROL: u32 = 2;
pub const SIGNAL_EVENT: u32 = 3;

pub const INVALID_SETTINGS_MESSAGE: &str = "the sample rate and block size must be above zero";
const PANIC_MESSAGE: &str = "the engine failed on this patch";

/// Parsed patch text, or the reason it could not be parsed.
pub struct DandrumPatch {
    patch: Option<KernelPatch>,
    base_directory: PathBuf,
    error: String,
}

/// `name` stays valid until the patch handle is destroyed.
#[repr(C)]
pub struct DandrumPatchPort {
    pub name: DandrumKernelStringView,
    pub direction: u32,
    pub signal_type: u32,
    pub channel_count: usize,
    pub default_value: f64,
    pub has_min: bool,
    pub min_value: f64,
    pub has_max: bool,
    pub max_value: f64,
}

fn text_view(text: &str) -> DandrumKernelStringView {
    DandrumKernelStringView {
        data: text.as_ptr().cast(),
        size: text.len(),
    }
}

fn channel_count(port: &Port) -> usize {
    match port.channels() {
        ChannelCount::Literal(channels) => *channels as usize,
        ChannelCount::Param(_) => 0,
    }
}

pub(super) fn or_failure<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err(PANIC_MESSAGE.to_string()))
}

fn library_failure(error: crate::module_library::ModuleLibrarySeedError) -> String {
    error.to_diagnostic().to_string()
}

fn prepare(
    patch: &KernelPatch,
    base_directory: &std::path::Path,
    sample_rate_hz: u32,
    max_block_size: u32,
) -> Result<Box<DandrumKernelInstrument>, String> {
    if sample_rate_hz == 0 || max_block_size == 0 {
        return Err(INVALID_SETTINGS_MESSAGE.to_string());
    }
    let declarations = patch
        .root()
        .ports()
        .iter()
        .filter(|port| port.signal_type() != SignalType::Event)
        .map(|port| PlanarBusDeclaration {
            name: port.name().to_string(),
            direction: port.direction(),
            channel_count: channel_count(port),
        })
        .collect::<Vec<_>>();
    let buses = planar_host_buses(&declarations)
        .ok_or("each root port needs a unique name and a fixed channel count")?;
    let settings = RenderSettings {
        sample_rate_hz,
        block_size_frames: max_block_size,
        duration_frames: u64::from(max_block_size),
    };
    let mut context = preparation::PreparationContext::new(base_directory, sample_rate_hz);
    if !crate::module_package::external_references(patch.root(), patch.registry()).is_empty() {
        let roots = crate::module_library::default_host_macro_roots().map_err(library_failure)?;
        context = context.with_macro_roots(roots);
    }
    let prepared = preparation::prepare_kernel_patch_for_planar_host_with_context(
        patch, &settings, &buses, &context,
    )
    .map_err(|error| error.to_string())?;
    build_kernel_instrument(
        patch,
        prepared,
        sample_rate_hz,
        max_block_size as usize,
        &declarations,
    )
}

/// Parses `yaml`. Samples and modules it names are found from `base_directory`.
/// A patch that does not parse still returns a handle, which holds the reason.
///
/// # Safety
/// A non-null `yaml` must be readable for `yaml_size` bytes and a non-null
/// `base_directory` must be a NUL-terminated C string, both for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_open(
    yaml: *const u8,
    yaml_size: usize,
    base_directory: *const std::ffi::c_char,
) -> *mut DandrumPatch {
    let Some(base_directory) = c_path(base_directory).filter(|_| !yaml.is_null()) else {
        return std::ptr::null_mut();
    };
    let bytes = unsafe { std::slice::from_raw_parts(yaml, yaml_size) };
    let parsed = or_failure(|| {
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        load_kernel_patch_str(text).map_err(|error| error.to_string())
    });
    let (patch, error) = match parsed {
        Ok(patch) => (Some(patch), String::new()),
        Err(error) => (None, error),
    };
    Box::into_raw(Box::new(DandrumPatch {
        patch,
        base_directory,
        error,
    }))
}

/// # Safety
/// `patch` must be null or a live handle from `dandrum_patch_open`, which this
/// call consumes together with every view taken from it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_destroy(patch: *mut DandrumPatch) {
    if !patch.is_null() {
        drop(unsafe { Box::from_raw(patch) });
    }
}

/// Why the last call to open or prepare failed; empty when it succeeded. The
/// view is valid until the patch is prepared again or destroyed.
///
/// # Safety
/// `patch` must be null or a live handle that nothing changes during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_error(
    patch: *const DandrumPatch,
) -> DandrumKernelStringView {
    ref_or!(patch, patch, text_view(""));
    text_view(&patch.error)
}

/// The patch's own name; empty if it has none or did not parse.
///
/// # Safety
/// `patch` must be null or a live handle that nothing changes during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_name(patch: *const DandrumPatch) -> DandrumKernelStringView {
    ref_or!(patch, patch, text_view(""));
    let name = patch
        .patch
        .as_ref()
        .and_then(|patch| patch.metadata().name());
    text_view(name.unwrap_or_default())
}

/// # Safety
/// `patch` must be null or a live handle that nothing changes during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_port_count(patch: *const DandrumPatch) -> usize {
    ref_or!(patch, patch, 0);
    patch
        .patch
        .as_ref()
        .map_or(0, |patch| patch.root().ports().len())
}

/// Describes a root port, in declaration order.
///
/// # Safety
/// `patch` must be null or a live handle that nothing changes during the call.
/// A non-null `output` must be aligned and writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_port(
    patch: *const DandrumPatch,
    index: usize,
    output: *mut DandrumPatchPort,
) -> bool {
    ref_or!(patch, patch, false);
    let port = patch
        .patch
        .as_ref()
        .and_then(|patch| patch.root().ports().get(index));
    let Some(port) = port.filter(|_| !output.is_null()) else {
        return false;
    };
    let control = port.control_default();
    let min = control.and_then(|control| control.min());
    let max = control.and_then(|control| control.max());
    let described = DandrumPatchPort {
        name: text_view(port.name()),
        direction: match port.direction() {
            PortDirection::Input => DIRECTION_INPUT,
            PortDirection::Output => DIRECTION_OUTPUT,
        },
        signal_type: match port.signal_type() {
            SignalType::Audio => SIGNAL_AUDIO,
            SignalType::Control => SIGNAL_CONTROL,
            SignalType::Event => SIGNAL_EVENT,
        },
        channel_count: channel_count(port),
        default_value: control.map_or(0.0, |control| control.default()),
        has_min: min.is_some(),
        min_value: min.unwrap_or_default(),
        has_max: max.is_some(),
        max_value: max.unwrap_or_default(),
    };
    unsafe { output.write(described) };
    true
}

/// Prepares the patch to play, or returns null and records the reason. Its host
/// buses are its audio and control root ports: a bus view's `bus_index` counts
/// those ports of the same direction in declaration order. A control input
/// without a view reads zero, not its default.
///
/// # Safety
/// `patch` must be null or a live handle used by nothing else during the call.
/// The returned instrument is owned by the caller and outlives the handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_prepare(
    patch: *mut DandrumPatch,
    sample_rate_hz: u32,
    max_block_size: u32,
) -> *mut DandrumKernelInstrument {
    mut_or!(patch, patch, std::ptr::null_mut());
    let Some(document) = &patch.patch else {
        return std::ptr::null_mut();
    };
    let prepared = or_failure(|| {
        prepare(
            document,
            &patch.base_directory,
            sample_rate_hz,
            max_block_size,
        )
    });
    match prepared {
        Ok(instrument) => {
            patch.error.clear();
            Box::into_raw(instrument)
        }
        Err(error) => {
            patch.error = error;
            std::ptr::null_mut()
        }
    }
}

#[cfg(test)]
mod tests;
