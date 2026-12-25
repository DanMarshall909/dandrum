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
    ports: Vec<PortMetadata>,
    input_bus_bindings: Vec<PreparedInputBusBinding>,
    output_bus_bindings: Vec<PreparedOutputBusBinding>,
    input_scratch: Vec<Vec<Vec<f32>>>,
    output_scratch: Vec<Vec<Vec<f32>>>,
    public_controls: Vec<KernelPublicControl>,
    ui_control_groups: Vec<Option<u8>>,
    max_block_size: usize,
}

/// Owns only copied preparation metadata. It deliberately excludes decoded PCM
/// so readers can outlive an engine replacement without retaining audio assets.
pub struct DandrumKernelUiSnapshot {
    sources: Vec<KernelUiSource>,
    maps: Vec<KernelUiMap>,
    public_control_groups: Vec<Option<u8>>,
}

/// Retains one prepared source independently of an instrument replacement.
/// Create, reduce and destroy only away from the audio callback.
pub struct DandrumKernelWaveformSource {
    source_id: String,
    sample: Arc<LoadedSample>,
}

struct KernelUiSource {
    declaration: crate::kernel::document::SampleSource,
    sample_rate_hz: u32,
    channel_count: u16,
    frame_count: u64,
}

struct KernelUiMap {
    declaration: crate::kernel::document::SampleMap,
    zones: Vec<KernelUiZone>,
}

struct KernelUiZone {
    declaration: crate::kernel::document::SampleZone,
    effective_region: crate::kernel::document::SampleRegion,
    source_index: usize,
    region_index: usize,
}

/// UTF-8 bytes owned by the returned snapshot or waveform source handle.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DandrumKernelStringView {
    pub data: *const c_char,
    pub size: usize,
}

#[repr(C)]
pub struct DandrumKernelUiSource {
    pub id: DandrumKernelStringView,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub frame_count: u64,
}

#[repr(C)]
pub struct DandrumKernelWaveformSourceInfo {
    pub source_id: DandrumKernelStringView,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub frame_count: u64,
    pub content_revision: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DandrumKernelWaveformBucket {
    pub start_frame: u64,
    pub end_frame: u64,
    pub minimum: f32,
    pub maximum: f32,
}

#[repr(C)]
pub struct DandrumKernelUiRegion {
    pub id: DandrumKernelStringView,
    pub start_frame: u64,
    pub end_frame: u64,
    pub root_note: i32,
    pub has_gain_db: bool,
    pub gain_db: f64,
    pub has_pan: bool,
    pub pan: f64,
    pub reverse: bool,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub playback_mode: DandrumKernelStringView,
    pub has_loop: bool,
    pub loop_mode: DandrumKernelStringView,
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub loop_crossfade_ms: f64,
}

#[repr(C)]
pub struct DandrumKernelUiSlice {
    pub id: DandrumKernelStringView,
    pub start_frame: u64,
    pub end_frame: u64,
}

#[repr(C)]
pub struct DandrumKernelUiMap {
    pub id: DandrumKernelStringView,
    pub selection_mode: DandrumKernelStringView,
    pub selection_seed: u64,
}

#[repr(C)]
pub struct DandrumKernelUiZone {
    pub id: DandrumKernelStringView,
    pub source_index: usize,
    pub region_index: usize,
    pub start_frame: u64,
    pub end_frame: u64,
    pub key_low: u8,
    pub key_high: u8,
    pub velocity_low: u8,
    pub velocity_high: u8,
    pub round_robin_group: DandrumKernelStringView,
    pub choke_group: DandrumKernelStringView,
    pub control_group: i32,
    pub weight: u32,
    pub has_gain_db: bool,
    pub gain_db: f64,
    pub has_pan: bool,
    pub pan: f64,
    pub has_pitch_semitones: bool,
    pub pitch_semitones: f64,
}

fn ui_string_view(value: &str) -> DandrumKernelStringView {
    DandrumKernelStringView {
        data: value.as_ptr().cast(),
        size: value.len(),
    }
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
}

fn build_kernel_instrument(
    patch: &crate::kernel::document::KernelPatch,
    prepared: preparation::PreparedKernelInstrument,
    sample_rate_hz: u32,
    max_block_size: usize,
    declarations: &[PlanarBusDeclaration],
) -> Option<Box<DandrumKernelInstrument>> {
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
        .collect::<Option<Vec<_>>>()?;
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
        return None;
    }
    Some(Box::new(DandrumKernelInstrument {
        prepared,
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

/// Call away from the audio callback while the engine is protected against
/// replacement. The returned copy has no pointers into the engine or PCM.
/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_snapshot_create(
    engine: *const DandrumKernelInstrument,
) -> *mut DandrumKernelUiSnapshot {
    ref_or!(engine, engine, std::ptr::null_mut());
    let assets = engine.prepared.sample_assets();
    let sources = assets
        .sources()
        .iter()
        .map(|source| KernelUiSource {
            declaration: source.declaration().clone(),
            sample_rate_hz: source.sample().sample_rate_hz(),
            channel_count: source.sample().source_channel_count(),
            frame_count: source.sample().frame_count() as u64,
        })
        .collect();
    let maps = assets
        .maps()
        .iter()
        .map(|declaration| {
            let prepared = assets
                .map_by_id(&declaration.id)
                .expect("prepared map is indexed by its declaration ID");
            KernelUiMap {
                declaration: declaration.clone(),
                zones: prepared
                    .zones()
                    .iter()
                    .map(|zone| KernelUiZone {
                        declaration: zone.declaration().clone(),
                        effective_region: zone.effective_region().clone(),
                        source_index: zone.source_index(),
                        region_index: zone.region_index(),
                    })
                    .collect(),
            }
        })
        .collect();
    Box::into_raw(Box::new(DandrumKernelUiSnapshot {
        sources,
        maps,
        public_control_groups: engine.ui_control_groups.clone(),
    }))
}

/// # Safety
/// `snapshot` must be null or the original owning pointer to a live
/// UI snapshot returned by its matching creation function.
/// All access to this handle and its borrowed views must have ended. The
/// non-null pointer is consumed exactly once and must not be used afterward.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_snapshot_destroy(
    snapshot: *mut DandrumKernelUiSnapshot,
) {
    if !snapshot.is_null() {
        drop(unsafe { Box::from_raw(snapshot) });
    }
}

/// The caller protects `engine` against replacement during this off-audio call.
/// # Safety
/// A non-null `engine` must point to a live kernel instrument.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_waveform_source_create(
    engine: *const DandrumKernelInstrument,
    source_index: usize,
) -> *mut DandrumKernelWaveformSource {
    ref_or!(engine, engine, std::ptr::null_mut());
    let Some(source) = engine.prepared.sample_assets().sources().get(source_index) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(DandrumKernelWaveformSource {
        source_id: source.id().to_owned(),
        sample: source.retained_sample(),
    }))
}

/// # Safety
/// `source` must be null or the original owning pointer to a live
/// retained waveform source returned by its matching creation function.
/// All access to this handle and its borrowed views must have ended. The
/// non-null pointer is consumed exactly once and must not be used afterward.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_waveform_source_destroy(
    source: *mut DandrumKernelWaveformSource,
) {
    if !source.is_null() {
        drop(unsafe { Box::from_raw(source) });
    }
}

/// # Safety
/// A non-null `source` must point to a live retained waveform source.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must designate aligned writable storage for one
/// `DandrumKernelWaveformSourceInfo`, without overlapping a handle or its borrowed storage.
/// Its previous contents need not be initialized.
/// Returned string views borrow `source`-owned UTF-8 byte ranges,
/// not C strings; keep `source` alive while reading them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_waveform_source_info(
    source: *const DandrumKernelWaveformSource,
    output: *mut DandrumKernelWaveformSourceInfo,
) -> bool {
    ref_or!(source, source, false);
    if output.is_null() {
        return false;
    }
    unsafe {
        output.write(DandrumKernelWaveformSourceInfo {
            source_id: ui_string_view(&source.source_id),
            sample_rate_hz: source.sample.sample_rate_hz(),
            channel_count: source.sample.source_channel_count(),
            frame_count: source.sample.frame_count() as u64,
            content_revision: *source.sample.content_revision(),
        });
    }
    true
}

/// `output` must point to `bucket_count` writable elements. Invalid requests
/// leave the caller buffer untouched.
/// # Safety
/// A non-null `source` must point to a live retained waveform source.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must be aligned writable storage for `bucket_count`
/// buckets, disjoint from the retained source. Prior initialization is not
/// required; invalid requests leave the destination unchanged.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_waveform_reduce(
    source: *const DandrumKernelWaveformSource,
    channel: u16,
    start_frame: u64,
    end_frame: u64,
    output: *mut DandrumKernelWaveformBucket,
    bucket_count: usize,
) -> bool {
    ref_or!(source, source, false);
    if output.is_null() {
        return false;
    }
    let Some(buckets) =
        source
            .sample
            .reduce_waveform(channel, start_frame, end_frame, bucket_count)
    else {
        return false;
    };
    for (index, bucket) in buckets.into_iter().enumerate() {
        unsafe {
            output.add(index).write(DandrumKernelWaveformBucket {
                start_frame: bucket.start_frame,
                end_frame: bucket.end_frame,
                minimum: bucket.minimum,
                maximum: bucket.maximum,
            });
        }
    }
    true
}

/// Copies contiguous, selected-channel source frames off the audio thread.
/// `output` holds `frame_count` writable floats; invalid requests leave it untouched.
/// # Safety
/// A non-null `source` must point to a live retained waveform source.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must be aligned writable storage for `frame_count`
/// floats, disjoint from the retained source. Prior initialization is not
/// required; invalid requests leave the destination unchanged.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_prepared_source_copy_channel(
    source: *const DandrumKernelWaveformSource,
    channel: u16,
    start_frame: u64,
    output: *mut f32,
    frame_count: usize,
) -> bool {
    ref_or!(source, source, false);
    if output.is_null()
        || channel >= source.sample.source_channel_count()
        || frame_count == 0
        || start_frame >= source.sample.frame_count() as u64
        || frame_count > source.sample.frame_count() - start_frame as usize
    {
        return false;
    }
    // Collect before touching the caller's buffer so a malformed source cannot
    // publish a partial window. The retained Arc owns the sample across reload.
    let start = start_frame as usize; // The validated bound fits this platform's usize.
    let Some(samples) = (start..start + frame_count)
        .map(|frame| source.sample.source_sample(channel, frame))
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    unsafe { std::ptr::copy_nonoverlapping(samples.as_ptr(), output, frame_count) };
    true
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_source_count(
    snapshot: *const DandrumKernelUiSnapshot,
) -> usize {
    ref_or!(snapshot, snapshot, 0);
    snapshot.sources.len()
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must designate aligned writable storage for one
/// `DandrumKernelUiSource`, without overlapping a handle or its borrowed storage.
/// Its previous contents need not be initialized.
/// Returned string views borrow `snapshot`-owned UTF-8 byte ranges,
/// not C strings; keep `snapshot` alive while reading them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_source(
    snapshot: *const DandrumKernelUiSnapshot,
    index: usize,
    output: *mut DandrumKernelUiSource,
) -> bool {
    ref_or!(snapshot, snapshot, false);
    if output.is_null() {
        return false;
    }
    let Some(source) = snapshot.sources.get(index) else {
        return false;
    };
    unsafe {
        output.write(DandrumKernelUiSource {
            id: ui_string_view(&source.declaration.id),
            sample_rate_hz: source.sample_rate_hz,
            channel_count: source.channel_count,
            frame_count: source.frame_count,
        });
    }
    true
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_region_count(
    snapshot: *const DandrumKernelUiSnapshot,
    source_index: usize,
) -> usize {
    ref_or!(snapshot, snapshot, 0);
    snapshot
        .sources
        .get(source_index)
        .map_or(0, |source| source.declaration.regions.len())
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must designate aligned writable storage for one
/// `DandrumKernelUiRegion`, without overlapping a handle or its borrowed storage.
/// Its previous contents need not be initialized.
/// Returned string views borrow `snapshot`-owned UTF-8 byte ranges,
/// not C strings; keep `snapshot` alive while reading them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_region(
    snapshot: *const DandrumKernelUiSnapshot,
    source_index: usize,
    region_index: usize,
    output: *mut DandrumKernelUiRegion,
) -> bool {
    ref_or!(snapshot, snapshot, false);
    if output.is_null() {
        return false;
    }
    let Some(region) = snapshot
        .sources
        .get(source_index)
        .and_then(|source| source.declaration.regions.get(region_index))
    else {
        return false;
    };
    let loop_settings = region.loop_settings.as_ref();
    unsafe {
        output.write(DandrumKernelUiRegion {
            id: ui_string_view(&region.id),
            start_frame: region.start_frame,
            end_frame: region.end_frame,
            root_note: region.root_note.map_or(-1, i32::from),
            has_gain_db: region.gain_db.is_some(),
            gain_db: region.gain_db.unwrap_or(0.0),
            has_pan: region.pan.is_some(),
            pan: region.pan.unwrap_or(0.0),
            reverse: region.reverse,
            fade_in_ms: region.fade_in_ms.unwrap_or(0.0),
            fade_out_ms: region.fade_out_ms.unwrap_or(0.0),
            playback_mode: ui_string_view(region.mapped_playback_mode()),
            has_loop: loop_settings.is_some(),
            loop_mode: ui_string_view(loop_settings.map_or("", |settings| &settings.mode)),
            loop_start_frame: loop_settings.map_or(0, |settings| settings.start_frame),
            loop_end_frame: loop_settings.map_or(0, |settings| settings.end_frame),
            loop_crossfade_ms: loop_settings
                .and_then(|settings| settings.crossfade_ms)
                .unwrap_or(0.0),
        });
    }
    true
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_slice_count(
    snapshot: *const DandrumKernelUiSnapshot,
    source_index: usize,
) -> usize {
    ref_or!(snapshot, snapshot, 0);
    snapshot
        .sources
        .get(source_index)
        .map_or(0, |source| source.declaration.slices.len())
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must designate aligned writable storage for one
/// `DandrumKernelUiSlice`, without overlapping a handle or its borrowed storage.
/// Its previous contents need not be initialized.
/// Returned string views borrow `snapshot`-owned UTF-8 byte ranges,
/// not C strings; keep `snapshot` alive while reading them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_slice(
    snapshot: *const DandrumKernelUiSnapshot,
    source_index: usize,
    slice_index: usize,
    output: *mut DandrumKernelUiSlice,
) -> bool {
    ref_or!(snapshot, snapshot, false);
    if output.is_null() {
        return false;
    }
    let Some(slice) = snapshot
        .sources
        .get(source_index)
        .and_then(|source| source.declaration.slices.get(slice_index))
    else {
        return false;
    };
    unsafe {
        output.write(DandrumKernelUiSlice {
            id: ui_string_view(&slice.id),
            start_frame: slice.start_frame,
            end_frame: slice.end_frame,
        });
    }
    true
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_map_count(
    snapshot: *const DandrumKernelUiSnapshot,
) -> usize {
    ref_or!(snapshot, snapshot, 0);
    snapshot.maps.len()
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must designate aligned writable storage for one
/// `DandrumKernelUiMap`, without overlapping a handle or its borrowed storage.
/// Its previous contents need not be initialized.
/// Returned string views borrow `snapshot`-owned UTF-8 byte ranges,
/// not C strings; keep `snapshot` alive while reading them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_map(
    snapshot: *const DandrumKernelUiSnapshot,
    index: usize,
    output: *mut DandrumKernelUiMap,
) -> bool {
    ref_or!(snapshot, snapshot, false);
    if output.is_null() {
        return false;
    }
    let Some(map) = snapshot.maps.get(index) else {
        return false;
    };
    unsafe {
        output.write(DandrumKernelUiMap {
            id: ui_string_view(&map.declaration.id),
            selection_mode: ui_string_view(
                map.declaration
                    .selection_mode
                    .as_deref()
                    .unwrap_or("first_match"),
            ),
            selection_seed: map.declaration.selection_seed,
        });
    }
    true
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_zone_count(
    snapshot: *const DandrumKernelUiSnapshot,
    map_index: usize,
) -> usize {
    ref_or!(snapshot, snapshot, 0);
    snapshot
        .maps
        .get(map_index)
        .map_or(0, |map| map.zones.len())
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must designate aligned writable storage for one
/// `DandrumKernelUiZone`, without overlapping a handle or its borrowed storage.
/// Its previous contents need not be initialized.
/// Returned string views borrow `snapshot`-owned UTF-8 byte ranges,
/// not C strings; keep `snapshot` alive while reading them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_zone(
    snapshot: *const DandrumKernelUiSnapshot,
    map_index: usize,
    zone_index: usize,
    output: *mut DandrumKernelUiZone,
) -> bool {
    ref_or!(snapshot, snapshot, false);
    if output.is_null() {
        return false;
    }
    let Some(zone) = snapshot
        .maps
        .get(map_index)
        .and_then(|map| map.zones.get(zone_index))
    else {
        return false;
    };
    unsafe {
        output.write(DandrumKernelUiZone {
            id: ui_string_view(zone.declaration.id.as_deref().unwrap_or("")),
            source_index: zone.source_index,
            region_index: zone.region_index,
            start_frame: zone.effective_region.start_frame,
            end_frame: zone.effective_region.end_frame,
            key_low: zone.declaration.key_range[0],
            key_high: zone.declaration.key_range[1],
            velocity_low: zone.declaration.velocity_range[0],
            velocity_high: zone.declaration.velocity_range[1],
            round_robin_group: ui_string_view(
                zone.declaration.round_robin_group.as_deref().unwrap_or(""),
            ),
            choke_group: ui_string_view(zone.declaration.choke_group.as_deref().unwrap_or("")),
            control_group: zone.declaration.control_group.map_or(-1, i32::from),
            weight: zone.declaration.weight.unwrap_or(1),
            has_gain_db: zone.declaration.gain_db.is_some(),
            gain_db: zone.declaration.gain_db.unwrap_or(0.0),
            has_pan: zone.declaration.pan.is_some(),
            pan: zone.declaration.pan.unwrap_or(0.0),
            has_pitch_semitones: zone.declaration.pitch_semitones.is_some(),
            pitch_semitones: zone.declaration.pitch_semitones.unwrap_or(0.0),
        });
    }
    true
}

/// # Safety
/// A non-null `snapshot` must point to a live UI snapshot.
/// Keep it alive and free of concurrent mutation or destruction during the call.
/// A non-null `output` must designate aligned writable storage for one
/// `i32`, without overlapping a handle or its borrowed storage.
/// Its previous contents need not be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dandrum_kernel_ui_public_control_group(
    snapshot: *const DandrumKernelUiSnapshot,
    index: usize,
    output: *mut i32,
) -> bool {
    ref_or!(snapshot, snapshot, false);
    if output.is_null() {
        return false;
    }
    let Some(group) = snapshot.public_control_groups.get(index) else {
        return false;
    };
    unsafe { output.write(group.map_or(0, i32::from)) };
    true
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
