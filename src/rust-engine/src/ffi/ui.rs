//! Away-from-audio-thread UI snapshot and waveform source FFI.

use super::{Arc, DandrumKernelInstrument, LoadedSample, c_char};

/// Owns only copied preparation metadata. It deliberately excludes decoded PCM
/// so readers can outlive an engine replacement without retaining audio assets.
pub struct DandrumKernelUiSnapshot {
    pub(super) sources: Vec<KernelUiSource>,
    pub(super) maps: Vec<KernelUiMap>,
    pub(super) public_control_groups: Vec<Option<u8>>,
}

/// Retains one prepared source independently of an instrument replacement.
/// Create, reduce and destroy only away from the audio callback.
pub struct DandrumKernelWaveformSource {
    pub(super) source_id: String,
    pub(super) sample: Arc<LoadedSample>,
}

pub(super) struct KernelUiSource {
    declaration: crate::kernel::document::SampleSource,
    sample_rate_hz: u32,
    channel_count: u16,
    frame_count: u64,
}

pub(super) struct KernelUiMap {
    declaration: crate::kernel::document::SampleMap,
    zones: Vec<KernelUiZone>,
}

pub(super) struct KernelUiZone {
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
