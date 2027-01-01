use std::collections::BTreeMap;
use std::ffi::{CStr, c_char};
use std::path::PathBuf;
use std::sync::Arc;

use crate::preparation;
use crate::realtime;

use crate::graph::{PortDirection, SignalType};
use crate::graph_processor::RealtimeGraphProcessor;
use crate::kernel::{ChannelCount, PortMetadata};
use crate::patch::RenderSettings;
use crate::sample::{LoadedSample, PreparedSamplerAssets};
use crate::script_report::ScriptReport;

macro_rules! mut_or {
    ($ptr:expr, $binding:ident, $ret:expr) => {
        let Some($binding) = (unsafe { $ptr.as_mut() }) else {
            return $ret;
        };
    };
}

macro_rules! ref_or {
    ($ptr:expr, $binding:ident, $ret:expr) => {
        let Some($binding) = (unsafe { $ptr.as_ref() }) else {
            return $ret;
        };
    };
}

mod patch_handle;
pub use patch_handle::*;
mod script;
pub use script::*;
mod ui;
pub use ui::*;

pub struct DandrumRealtimeEventQueue {
    queue: realtime::RealtimeEventQueue,
}

/// The caller owns every name pointer for the duration of preparation.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DandrumKernelBusDeclaration {
    pub name: *const c_char,
    pub direction: u32,
    pub channel_count: usize,
}

/// Input channel pointers remain caller-owned and are read only during render.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DandrumKernelInputBusView {
    pub name: *const c_char,
    pub channels: *const *const f32,
    pub channel_count: usize,
    pub frame_capacity: usize,
    pub bus_index: usize,
}

/// Output channel pointers remain caller-owned and are written only on success.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DandrumKernelOutputBusView {
    pub name: *const c_char,
    pub channels: *const *mut f32,
    pub channel_count: usize,
    pub frame_capacity: usize,
    pub bus_index: usize,
}

struct PreparedInputBusBinding {
    root_index: Option<usize>,
    channel_count: usize,
}

struct PreparedOutputBusBinding {
    root_index: usize,
    channel_count: usize,
}

pub struct DandrumKernelInstrument {
    prepared: preparation::PreparedKernelInstrument,
    runtime: RealtimeGraphProcessor,
    script_reports: Vec<Arc<ScriptReport>>,
    ports: Vec<PortMetadata>,
    input_bus_bindings: Vec<PreparedInputBusBinding>,
    output_bus_bindings: Vec<PreparedOutputBusBinding>,
    input_scratch: Vec<Vec<Vec<f32>>>,
    output_scratch: Vec<Vec<Vec<f32>>>,
    public_controls: Vec<KernelPublicControl>,
    ui_control_groups: Vec<Option<u8>>,
    max_block_size: usize,
}

fn sample_control_group(root: &crate::kernel::GraphDefinition, port_name: &str) -> Option<u8> {
    let port = root.ports().iter().find(|port| port.name() == port_name)?;
    let [target] = port.internal_targets() else {
        return None;
    };
    let node = root
        .nodes()
        .iter()
        .find(|node| node.id() == target.node())?;
    if node.definition_ref() != "sample_map_player" {
        return None;
    }
    let (group, _) = target.port().strip_prefix("group_")?.split_once('_')?;
    group.parse::<u8>().ok().filter(|group| *group > 0)
}

struct KernelPublicControl {
    input_index: Option<usize>,
    value: f32,
    min: Option<f64>,
    max: Option<f64>,
}

/// Owned planar-host configuration shared by the file FFI and native session facade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanarBusDeclaration {
    pub name: String,
    pub direction: PortDirection,
    pub channel_count: usize,
}

pub fn planar_host_buses(declarations: &[PlanarBusDeclaration]) -> Option<preparation::HostBuses> {
    let mut buses = preparation::HostBuses::new();
    let mut inputs = BTreeMap::new();
    let mut outputs = BTreeMap::new();
    for declaration in declarations {
        if declaration.name.is_empty() || declaration.channel_count == 0 {
            return None;
        }
        match declaration.direction {
            PortDirection::Input
                if inputs
                    .insert(declaration.name.clone(), declaration.channel_count)
                    .is_none() =>
            {
                buses = buses.with_input(&declaration.name, declaration.channel_count);
            }
            PortDirection::Output
                if outputs
                    .insert(declaration.name.clone(), declaration.channel_count)
                    .is_none() =>
            {
                buses = buses.with_output(&declaration.name, declaration.channel_count);
            }
            _ => return None,
        }
    }
    Some(buses)
}

/// Builds the planar FFI runtime from a session's already-prepared candidate.
/// Parsing here recovers only public-control metadata; it never resolves or
/// decodes resources a second time.
pub fn kernel_instrument_from_prepared_yaml(
    yaml: &str,
    prepared: preparation::PreparedKernelInstrument,
    sample_rate_hz: u32,
    max_block_size: usize,
    declarations: &[PlanarBusDeclaration],
) -> Option<Box<DandrumKernelInstrument>> {
    if sample_rate_hz == 0 || max_block_size == 0 {
        return None;
    }
    let patch = crate::kernel::document::load_kernel_patch_str(yaml).ok()?;
    let input_names = declarations
        .iter()
        .filter(|declaration| declaration.direction == PortDirection::Input)
        .map(|declaration| declaration.name.clone())
        .collect::<Vec<_>>();
    let output_names = declarations
        .iter()
        .filter(|declaration| declaration.direction == PortDirection::Output)
        .map(|declaration| declaration.name.clone())
        .collect::<Vec<_>>();
    if planar_host_buses(declarations).is_none()
        || patch.root().ports().iter().any(|port| {
            port.signal_type() == SignalType::Event
                && match port.direction() {
                    PortDirection::Input => input_names.contains(&port.name().to_string()),
                    PortDirection::Output => output_names.contains(&port.name().to_string()),
                }
        })
    {
        return None;
    }
    build_kernel_instrument(
        &patch,
        prepared,
        sample_rate_hz,
        max_block_size,
        declarations,
    )
    .ok()
}

/// Starts the reason for refusing a patch; the modules at fault follow it.
pub const NOT_LIVE_MESSAGE: &str = "these modules cannot play live";

fn build_kernel_instrument(
    patch: &crate::kernel::document::KernelPatch,
    prepared: preparation::PreparedKernelInstrument,
    sample_rate_hz: u32,
    max_block_size: usize,
    declarations: &[PlanarBusDeclaration],
) -> Result<Box<DandrumKernelInstrument>, String> {
    let ports = prepared.root_port_metadata();
    let prepared_input_names = ports
        .iter()
        .filter(|port| port.direction() == PortDirection::Input)
        .map(|port| port.name().to_string())
        .collect::<Vec<_>>();
    let prepared_output_names = ports
        .iter()
        .filter(|port| port.direction() == PortDirection::Output)
        .map(|port| port.name().to_string())
        .collect::<Vec<_>>();
    let planar_output_names = ports
        .iter()
        .filter(|port| {
            port.direction() == PortDirection::Output && port.signal_type() != SignalType::Event
        })
        .map(|port| port.name().to_string())
        .collect::<Vec<_>>();
    let input_bus_bindings = declarations
        .iter()
        .filter(|declaration| declaration.direction == PortDirection::Input)
        .map(|declaration| PreparedInputBusBinding {
            root_index: prepared_input_names
                .iter()
                .position(|candidate| candidate == &declaration.name),
            channel_count: declaration.channel_count,
        })
        .collect::<Vec<_>>();
    let output_bus_bindings = declarations
        .iter()
        .filter(|declaration| declaration.direction == PortDirection::Output)
        .map(|declaration| {
            planar_output_names
                .contains(&declaration.name)
                .then(|| {
                    prepared_output_names
                        .iter()
                        .position(|candidate| candidate == &declaration.name)
                        .map(|root_index| PreparedOutputBusBinding {
                            root_index,
                            channel_count: declaration.channel_count,
                        })
                })
                .flatten()
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("a host output bus names no audio or control output of the patch")?;
    let scratch = |direction| {
        ports
            .iter()
            .filter(|port| port.direction() == direction)
            .map(|port| {
                let ChannelCount::Literal(channels) = port.channels() else {
                    unreachable!("prepared root channels are resolved")
                };
                vec![vec![0.0; max_block_size]; *channels as usize]
            })
            .collect::<Vec<_>>()
    };
    let input_scratch = scratch(PortDirection::Input);
    let output_scratch = scratch(PortDirection::Output);
    let public_controls = patch
        .preset_surface()
        .parameters()
        .iter()
        .map(|alias| KernelPublicControl {
            input_index: prepared_input_names
                .iter()
                .position(|name| name == alias.port_name())
                .filter(|_| {
                    declarations.iter().any(|declaration| {
                        declaration.direction == PortDirection::Input
                            && declaration.name == alias.port_name()
                    })
                }),
            value: alias.control_default().default() as f32,
            min: alias.control_default().min(),
            max: alias.control_default().max(),
        })
        .collect();
    let ui_control_groups = patch
        .preset_surface()
        .parameters()
        .iter()
        .map(|alias| sample_control_group(patch.root(), alias.port_name()))
        .collect();
    let runtime = RealtimeGraphProcessor::from_compiled_patch(
        prepared.compiled_patch().clone(),
        sample_rate_hz as f32,
        &PreparedSamplerAssets::empty(),
        max_block_size,
    );
    if !runtime.can_render_root_buses() {
        return Err(format!(
            "{NOT_LIVE_MESSAGE}: {}",
            runtime.modules_blocking_live_play().join(", ")
        ));
    }
    Ok(Box::new(DandrumKernelInstrument {
        prepared,
        script_reports: runtime.script_reports().to_vec(),
        runtime,
        ports,
        input_bus_bindings,
        output_bus_bindings,
        input_scratch,
        output_scratch,
        public_controls,
        ui_control_groups,
        max_block_size,
    }))
}

unsafe fn ffi_name(pointer: &*const c_char) -> Option<&str> {
    if pointer.is_null() {
        return None;
    }
    // The returned borrow is used only within the current FFI call. It is
    // never stored; the caller must keep the C string valid for that call.
    unsafe { CStr::from_ptr(*pointer) }.to_str().ok()
}

/// # Safety
/// A non-null `path` must point to a readable NUL-terminated C string
/// that remains valid throughout the call; invalid UTF-8 is rejected.
/// A nonempty `declarations` array must contain `declaration_count` initialized
/// records with readable NUL-terminated `name` strings for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_prepare_file(
    path: *const c_char,
    sample_rate_hz: u32,
    max_block_size: usize,
    declarations: *const DandrumKernelBusDeclaration,
    declaration_count: usize,
) -> *mut DandrumKernelInstrument {
    if sample_rate_hz == 0
        || max_block_size == 0
        || (declaration_count > 0 && declarations.is_null())
    {
        return std::ptr::null_mut();
    }
    let Some(path) = c_path(path) else {
        return std::ptr::null_mut();
    };
    let Ok(patch) = crate::kernel::document::load_kernel_patch_file(&path) else {
        return std::ptr::null_mut();
    };
    let declared = if declaration_count == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(declarations, declaration_count) }
    };
    let mut buses = preparation::HostBuses::new();
    let mut declared_inputs = BTreeMap::new();
    let mut declared_outputs = BTreeMap::new();
    let mut declared_input_order = Vec::new();
    let mut declared_output_order = Vec::new();
    for declaration in declared {
        let Some(name) = (unsafe { ffi_name(&declaration.name) }) else {
            return std::ptr::null_mut();
        };
        if name.is_empty() || declaration.channel_count == 0 {
            return std::ptr::null_mut();
        }
        match declaration.direction {
            1 if declared_inputs
                .insert(name.to_string(), declaration.channel_count)
                .is_none() =>
            {
                buses = buses.with_input(name, declaration.channel_count);
                declared_input_order.push((name.to_string(), declaration.channel_count));
            }
            2 if declared_outputs
                .insert(name.to_string(), declaration.channel_count)
                .is_none() =>
            {
                buses = buses.with_output(name, declaration.channel_count);
                declared_output_order.push((name.to_string(), declaration.channel_count));
            }
            _ => return std::ptr::null_mut(),
        }
    }
    for port in patch.root().ports() {
        if port.signal_type() != SignalType::Event {
            continue;
        }
        match port.direction() {
            PortDirection::Input if declared_inputs.contains_key(port.name()) => {
                return std::ptr::null_mut();
            }
            PortDirection::Output if declared_outputs.contains_key(port.name()) => {
                return std::ptr::null_mut();
            }
            PortDirection::Output => {}
            PortDirection::Input => {}
        }
    }
    let settings = RenderSettings {
        sample_rate_hz,
        block_size_frames: max_block_size as u32,
        duration_frames: max_block_size as u64,
    };
    if usize::try_from(settings.block_size_frames).ok() != Some(max_block_size) {
        return std::ptr::null_mut();
    }
    let references = crate::module_package::external_references(patch.root(), patch.registry());
    let mut context = preparation::PreparationContext::new(
        path.parent().unwrap_or_else(|| std::path::Path::new(".")),
        sample_rate_hz,
    );
    if !references.is_empty() {
        let Ok(roots) = crate::module_library::default_host_macro_roots() else {
            return std::ptr::null_mut();
        };
        context = context.with_macro_roots(roots);
    }
    let Ok(prepared) = preparation::prepare_kernel_patch_for_planar_host_with_context(
        &patch, &settings, &buses, &context,
    ) else {
        return std::ptr::null_mut();
    };
    let declarations = declared_input_order
        .into_iter()
        .map(|(name, channel_count)| PlanarBusDeclaration {
            name,
            direction: PortDirection::Input,
            channel_count,
        })
        .chain(
            declared_output_order
                .into_iter()
                .map(|(name, channel_count)| PlanarBusDeclaration {
                    name,
                    direction: PortDirection::Output,
                    channel_count,
                }),
        )
        .collect::<Vec<_>>();
    build_kernel_instrument(
        &patch,
        prepared,
        sample_rate_hz,
        max_block_size,
        &declarations,
    )
    .map(Box::into_raw)
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Access must be exclusive for this call, including against reads and
/// destruction; the handle is not internally synchronized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_set_public_numeric_parameter_by_slot(
    engine: *mut DandrumKernelInstrument,
    slot_index: usize,
    value: f64,
) -> bool {
    mut_or!(engine, engine, false);
    let Some(control) = engine.public_controls.get_mut(slot_index) else {
        return false;
    };
    if control.input_index.is_none()
        || !value.is_finite()
        || control.min.is_some_and(|min| value < min)
        || control.max.is_some_and(|max| value > max)
        || !(value as f32).is_finite()
    {
        return false;
    }
    control.value = value as f32;
    true
}

/// # Safety
/// `engine` must be null or the original owning pointer to a live
/// kernel instrument returned by its matching creation function.
/// All access to this handle and its borrowed views must have ended. The
/// non-null pointer is consumed exactly once and must not be used afterward.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_destroy(engine: *mut DandrumKernelInstrument) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_root_port_count(
    engine: *const DandrumKernelInstrument,
) -> usize {
    ref_or!(engine, engine, 0);
    engine.ports.len()
}

/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `name` must be writable for `name_capacity` bytes
/// and must not overlap storage borrowed from a handle.
/// Non-null output pointers must be aligned and writable for their declared
/// pointee types, disjoint from handles and their borrowed storage. Their prior
/// contents need not be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_root_port(
    engine: *const DandrumKernelInstrument,
    index: usize,
    name: *mut c_char,
    name_capacity: usize,
    direction: *mut u32,
    signal_type: *mut u32,
    channels: *mut usize,
) -> bool {
    ref_or!(engine, engine, false);
    let Some(port) = engine.ports.get(index) else {
        return false;
    };
    if direction.is_null()
        || signal_type.is_null()
        || channels.is_null()
        || name.is_null()
        || name_capacity <= port.name().len()
    {
        return false;
    }
    let ChannelCount::Literal(channel_count) = port.channels() else {
        return false;
    };
    let direction_code = match port.direction() {
        PortDirection::Input => 1,
        PortDirection::Output => 2,
    };
    let signal_code = match port.signal_type() {
        SignalType::Audio => 1,
        SignalType::Control => 2,
        SignalType::Event => 3,
    };
    unsafe {
        *direction = direction_code;
        *signal_type = signal_code;
        *channels = *channel_count as usize;
    }
    copy_string_to_c_buffer(port.name(), name, name_capacity)
}

/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_total_latency_samples(
    engine: *const DandrumKernelInstrument,
) -> u32 {
    ref_or!(engine, engine, 0);
    engine.prepared.total_latency_samples()
}

/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Access must be exclusive for this call, including against reads and
/// destruction; the handle is not internally synchronized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_note_on_at(
    engine: *mut DandrumKernelInstrument,
    note: u8,
    velocity: u8,
    frame_offset: usize,
) -> bool {
    mut_or!(engine, engine, false);
    if note > 127 || velocity > 127 || frame_offset >= engine.max_block_size {
        return false;
    }
    engine
        .runtime
        .try_note_on_at(note, velocity, frame_offset as u32)
}

/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Access must be exclusive for this call, including against reads and
/// destruction; the handle is not internally synchronized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_note_off_at(
    engine: *mut DandrumKernelInstrument,
    note: u8,
    frame_offset: usize,
) -> bool {
    mut_or!(engine, engine, false);
    if note > 127 || frame_offset >= engine.max_block_size {
        return false;
    }
    engine.runtime.try_note_off_at(note, frame_offset as u32)
}

/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Access must be exclusive for this call, including against reads and
/// destruction; the handle is not internally synchronized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_reset(engine: *mut DandrumKernelInstrument) -> bool {
    mut_or!(engine, engine, false);
    engine.runtime.reset();
    true
}

/// # Safety
/// A non-null `engine` must be a live kernel instrument, exclusively
/// accessible for this call, including against metadata reads and destruction.
/// Nonempty descriptor arrays must contain their declared number of initialized
/// views; each channel-pointer array must contain `channel_count` initialized
/// pointers. Accessed input channels must hold `frames` readable floats and
/// output channels must hold `frames` aligned writable floats. Keep descriptor
/// and pointer arrays unchanged, and output buffers disjoint from them and the
/// instrument. All inputs are copied before outputs are written, so ordinary
/// input/output sample-buffer reuse is allowed. Bus `name` fields are unused.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_render(
    engine: *mut DandrumKernelInstrument,
    inputs: *const DandrumKernelInputBusView,
    input_count: usize,
    outputs: *const DandrumKernelOutputBusView,
    output_count: usize,
    frames: usize,
) -> usize {
    mut_or!(engine, engine, 0);
    if frames == 0
        || frames > engine.max_block_size
        || (input_count > 0 && inputs.is_null())
        || (output_count > 0 && outputs.is_null())
        || engine.output_bus_bindings.is_empty()
        || output_count != engine.output_bus_bindings.len()
    {
        return 0;
    }
    let input_views = if input_count == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(inputs, input_count) }
    };
    let output_views = if output_count == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(outputs, output_count) }
    };

    // Validate every pointer and shape before reading inputs or writing outputs.
    for (index, view) in input_views.iter().enumerate() {
        let Some(binding) = engine.input_bus_bindings.get(view.bus_index) else {
            return 0;
        };
        if binding.channel_count != view.channel_count
            || view.frame_capacity < frames
            || view.channels.is_null()
            || input_views[..index]
                .iter()
                .any(|prior| prior.bus_index == view.bus_index)
        {
            return 0;
        }
        let channels = unsafe { std::slice::from_raw_parts(view.channels, view.channel_count) };
        if channels.iter().any(|pointer| pointer.is_null()) {
            return 0;
        }
    }
    for (index, view) in output_views.iter().enumerate() {
        let Some(binding) = engine.output_bus_bindings.get(view.bus_index) else {
            return 0;
        };
        if binding.channel_count != view.channel_count
            || view.frame_capacity < frames
            || view.channels.is_null()
            || output_views[..index]
                .iter()
                .any(|prior| prior.bus_index == view.bus_index)
        {
            return 0;
        }
        let channels = unsafe { std::slice::from_raw_parts(view.channels, view.channel_count) };
        if channels.iter().any(|pointer| pointer.is_null()) {
            return 0;
        }
    }
    for bus in engine.input_scratch.iter_mut() {
        for channel in bus.iter_mut() {
            channel.resize(frames, 0.0);
            channel.fill(0.0);
        }
    }
    for control in &engine.public_controls {
        if let Some(index) = control.input_index {
            for channel in &mut engine.input_scratch[index] {
                channel.fill(control.value);
            }
        }
    }
    for bus in engine.output_scratch.iter_mut() {
        for channel in bus.iter_mut() {
            channel.resize(frames, 0.0);
        }
    }
    for view in input_views {
        let Some(index) = engine.input_bus_bindings[view.bus_index].root_index else {
            continue; // A declared host input without a root port is ignored.
        };
        let channels = unsafe { std::slice::from_raw_parts(view.channels, view.channel_count) };
        for (destination, source) in engine.input_scratch[index].iter_mut().zip(channels) {
            destination.copy_from_slice(unsafe { std::slice::from_raw_parts(*source, frames) });
        }
    }
    if engine
        .runtime
        .render_root_buses(&engine.input_scratch, &mut engine.output_scratch)
        != frames
    {
        return 0;
    }
    for view in output_views {
        let index = engine.output_bus_bindings[view.bus_index].root_index;
        let channels = unsafe { std::slice::from_raw_parts(view.channels, view.channel_count) };
        for (source, destination) in engine.output_scratch[index].iter().zip(channels) {
            unsafe { std::ptr::copy_nonoverlapping(source.as_ptr(), *destination, frames) };
        }
    }
    frames
}

/// # Safety
/// A non-null `path` must point to a readable NUL-terminated C string
/// that remains valid throughout the call; invalid UTF-8 is rejected.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_public_numeric_parameter_count(
    path: *const c_char,
) -> usize {
    let Some(path) = c_path(path) else {
        return 0;
    };
    let Ok(patch) = crate::kernel::document::load_kernel_patch_file(&path) else {
        return 0;
    };
    patch.preset_surface().parameters().len()
}

/// # Safety
/// A non-null `path` must point to a readable NUL-terminated C string
/// that remains valid throughout the call; invalid UTF-8 is rejected.
/// A non-null `buffer` must be writable for `capacity` bytes
/// and must not overlap storage borrowed from a handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_public_numeric_parameter_port_name(
    path: *const c_char,
    index: usize,
    buffer: *mut c_char,
    capacity: usize,
) -> bool {
    let Some(path) = c_path(path) else {
        return false;
    };
    let Ok(patch) = crate::kernel::document::load_kernel_patch_file(&path) else {
        return false;
    };
    let Some(alias) = patch.preset_surface().parameters().get(index) else {
        return false;
    };
    copy_string_to_c_buffer(alias.port_name(), buffer, capacity)
}

/// # Safety
/// A non-null `path` must point to a readable NUL-terminated C string
/// that remains valid throughout the call; invalid UTF-8 is rejected.
/// A non-null `id_buffer` must be writable for `id_buffer_capacity` bytes
/// and must not overlap storage borrowed from a handle.
/// A non-null `name_buffer` must be writable for `name_buffer_capacity` bytes
/// and must not overlap storage borrowed from a handle.
/// Non-null output pointers must be aligned and writable for their declared
/// pointee types, disjoint from handles and their borrowed storage. Their prior
/// contents need not be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_patch_public_numeric_parameter_descriptor(
    path: *const c_char,
    index: usize,
    id_buffer: *mut c_char,
    id_buffer_capacity: usize,
    name_buffer: *mut c_char,
    name_buffer_capacity: usize,
    default_value: *mut f64,
    min_value: *mut f64,
    max_value: *mut f64,
) -> bool {
    let Some(path) = c_path(path) else {
        return false;
    };
    let Ok(patch) = crate::kernel::document::load_kernel_patch_file(&path) else {
        return false;
    };
    let Some(target) = patch.preset_surface().parameters().get(index) else {
        return false;
    };
    if default_value.is_null() || min_value.is_null() || max_value.is_null() {
        return false;
    }
    let control = target.control_default();
    unsafe {
        *default_value = control.default();
        *min_value = control.min().unwrap_or(0.0);
        *max_value = control.max().unwrap_or(1.0);
    }
    copy_string_to_c_buffer(target.name(), id_buffer, id_buffer_capacity)
        && copy_string_to_c_buffer(target.name(), name_buffer, name_buffer_capacity)
}

#[unsafe(no_mangle)]
pub extern "C" fn dandrum_realtime_event_queue_create(
    capacity: usize,
) -> *mut DandrumRealtimeEventQueue {
    Box::into_raw(Box::new(DandrumRealtimeEventQueue {
        queue: realtime::RealtimeEventQueue::with_capacity(capacity),
    }))
}

/// # Safety
/// `queue` must be null or the original owning pointer to a live
/// realtime event queue returned by its matching creation function.
/// All access to this handle and its borrowed views must have ended. The
/// non-null pointer is consumed exactly once and must not be used afterward.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_realtime_event_queue_destroy(
    queue: *mut DandrumRealtimeEventQueue,
) {
    if !queue.is_null() {
        drop(unsafe { Box::from_raw(queue) });
    }
}

/// # Safety
/// A non-null `queue` must point to a live realtime event queue.
/// Access must be exclusive for this call, including against reads and
/// destruction; the handle is not internally synchronized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_realtime_event_queue_note_on(
    queue: *mut DandrumRealtimeEventQueue,
    note: u8,
    velocity: u8,
) -> u8 {
    submit_realtime_queue_event(queue, realtime::RealtimeEvent::NoteOn { note, velocity })
}

/// # Safety
/// A non-null `queue` must point to a live realtime event queue.
/// Access must be exclusive for this call, including against reads and
/// destruction; the handle is not internally synchronized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_realtime_event_queue_note_off(
    queue: *mut DandrumRealtimeEventQueue,
    note: u8,
) -> u8 {
    submit_realtime_queue_event(queue, realtime::RealtimeEvent::NoteOff { note })
}

/// # Safety
/// A non-null `queue` must point to a live realtime event queue.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_realtime_event_queue_dropped_count(
    queue: *const DandrumRealtimeEventQueue,
) -> usize {
    ref_or!(queue, queue, 0);

    queue.queue.dropped_events()
}

fn submit_realtime_queue_event(
    queue: *mut DandrumRealtimeEventQueue,
    event: realtime::RealtimeEvent,
) -> u8 {
    mut_or!(queue, queue, 1);

    match queue.queue.submit(event) {
        realtime::RealtimeEventSubmitStatus::Accepted => 0,
        realtime::RealtimeEventSubmitStatus::Dropped => 1,
    }
}

fn c_path(path: *const c_char) -> Option<PathBuf> {
    c_string(path).map(PathBuf::from)
}

fn c_string<'a>(value: *const c_char) -> Option<&'a str> {
    if value.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(value) }.to_str().ok()
}

fn copy_string_to_c_buffer(value: &str, buffer: *mut c_char, capacity: usize) -> bool {
    if buffer.is_null() || capacity == 0 {
        return false;
    }

    let bytes = value.as_bytes();
    let copied = bytes.len().min(capacity - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast::<u8>(), copied);
        *buffer.add(copied) = 0;
    }
    true
}

#[cfg(test)]
mod tests;
