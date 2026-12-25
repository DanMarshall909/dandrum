//! Validation and preparation of the sample sources, maps and zones a patch declares.

use super::{KernelPreparationError, PreparationContext, ResolvedResource, ResourceResolver};
use crate::builtins::module_types;
use crate::compiled_patch::SampleMapKeyLookup;
use crate::diagnostics;
use crate::diagnostics::{Diagnostic, Severity};
use crate::kernel::document::{
    KernelPatch, SampleAssets, SampleMap, SampleRegion, SampleSlice, SampleSource, SampleZone,
};
use crate::kernel::{ResourceOrigin, StaticArg, StaticValue};
use crate::sample::LoadedSample;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreparedSampleAssets {
    sources: Vec<PreparedSampleSource>,
    maps: Vec<SampleMap>,
    prepared_maps: Vec<PreparedSampleMap>,
    map_indices: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSampleSource {
    declaration: SampleSource,
    pub(super) resource: ResolvedResource,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSampleMap {
    declaration: SampleMap,
    zones: Vec<PreparedSampleZone>,
    pub(super) key_candidates: SampleMapKeyLookup,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSampleZone {
    declaration: SampleZone,
    effective_region: SampleRegion,
    source_index: usize,
    region_index: usize,
}

impl PreparedSampleAssets {
    pub fn sources(&self) -> &[PreparedSampleSource] {
        &self.sources
    }

    pub fn maps(&self) -> &[SampleMap] {
        &self.maps
    }

    pub fn map_by_id(&self, id: &str) -> Option<&PreparedSampleMap> {
        self.map_indices
            .get(id)
            .and_then(|index| self.prepared_maps.get(*index))
    }
}

impl PreparedSampleMap {
    pub fn selection_seed(&self) -> u64 {
        self.declaration.selection_seed
    }

    pub fn selection_mode(&self) -> Option<&str> {
        self.declaration.selection_mode.as_deref()
    }

    pub fn zones(&self) -> &[PreparedSampleZone] {
        &self.zones
    }

    pub fn candidate_zone_indices(&self, note: u8) -> &[usize] {
        crate::compiled_patch::sample_map_candidates_for_note(&self.key_candidates, note)
    }
}

impl PreparedSampleZone {
    pub fn declaration(&self) -> &SampleZone {
        &self.declaration
    }

    pub fn effective_region(&self) -> &SampleRegion {
        &self.effective_region
    }

    pub fn source_index(&self) -> usize {
        self.source_index
    }

    pub fn region_index(&self) -> usize {
        self.region_index
    }
}

impl PreparedSampleSource {
    pub fn id(&self) -> &str {
        &self.declaration.id
    }

    pub fn sample(&self) -> &LoadedSample {
        self.resource.sample()
    }

    pub(crate) fn retained_sample(&self) -> Arc<LoadedSample> {
        self.resource.shared_sample()
    }

    pub fn declaration(&self) -> &SampleSource {
        &self.declaration
    }

    /// Slice numbers follow the authored table order and need no render-time search.
    pub fn slice(&self, index: usize) -> Option<&SampleSlice> {
        self.declaration.slices.get(index)
    }
}

pub(super) fn sample_preparation_error(
    code: &'static str,
    message: impl Into<String>,
) -> KernelPreparationError {
    diagnostics::Diagnostics::from(Diagnostic::new(code, Severity::Error, message.into())).into()
}

pub(super) fn validate_sample_module_options(
    patch: &KernelPatch,
) -> Result<(), KernelPreparationError> {
    for node in patch.root().nodes() {
        if node.definition_ref() == module_types::SAMPLE_MAP_PLAYER
            && let Some(StaticArg::Literal(StaticValue::Int(max_voices))) =
                node.static_args().get("max_voices")
            && !(1..=128).contains(max_voices)
        {
            return Err(sample_preparation_error(
                diagnostics::error_codes::KERNEL_SAMPLE_INVALID_VOICE_LIMIT,
                format!(
                    "sample_map_player '{}' max_voices must be 1..=128",
                    node.id().as_str()
                ),
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_sample_declarations(
    assets: &SampleAssets,
) -> Result<(), KernelPreparationError> {
    for source in &assets.sample_sources {
        for region in &source.regions {
            let playback_mode = region.mapped_playback_mode();
            if !matches!(playback_mode, "one_shot" | "gated" | "looped") {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_UNSUPPORTED_MODE,
                    format!(
                        "sample source '{}' region '{}' does not support playback mode '{}'",
                        source.id, region.id, playback_mode
                    ),
                ));
            }
            if (playback_mode == "looped") != region.loop_settings.is_some() {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_LOOP,
                    format!(
                        "sample source '{}' region '{}' requires loop points only in looped playback mode",
                        source.id, region.id
                    ),
                ));
            }
            if region.start_frame >= region.end_frame {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_REGION,
                    format!(
                        "sample source '{}' region '{}' must have end_frame after start_frame",
                        source.id, region.id
                    ),
                ));
            }
            if region.pan.is_some_and(|pan| !(-1.0..=1.0).contains(&pan))
                || region
                    .gain_db
                    .is_some_and(|gain| !(-96.0..=24.0).contains(&gain))
                || region.fade_in_ms.is_some_and(|fade| fade < 0.0)
                || region.fade_out_ms.is_some_and(|fade| fade < 0.0)
            {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_REGION,
                    format!(
                        "sample source '{}' region '{}' has invalid gain, pan, or fade values",
                        source.id, region.id
                    ),
                ));
            }
            if let Some(loop_settings) = &region.loop_settings {
                if loop_settings.mode != "forward" {
                    return Err(sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_UNSUPPORTED_MODE,
                        format!(
                            "sample source '{}' region '{}' does not support loop mode '{}'",
                            source.id, region.id, loop_settings.mode
                        ),
                    ));
                }
                if loop_settings.start_frame < region.start_frame
                    || loop_settings.start_frame >= loop_settings.end_frame
                    || loop_settings.end_frame > region.end_frame
                    || loop_settings.crossfade_ms.is_some_and(|fade| fade < 0.0)
                {
                    return Err(sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_INVALID_LOOP,
                        format!(
                            "sample source '{}' region '{}' has loop points outside its playback window",
                            source.id, region.id
                        ),
                    ));
                }
            }
        }
    }
    for map in &assets.sample_maps {
        for zone in &map.zones {
            if zone.key_range[0] > zone.key_range[1]
                || zone.velocity_range[0] > zone.velocity_range[1]
                || zone
                    .gain_db
                    .is_some_and(|gain| !(-96.0..=24.0).contains(&gain))
                || zone.pan.is_some_and(|pan| !(-1.0..=1.0).contains(&pan))
                || zone
                    .pitch_semitones
                    .is_some_and(|pitch| !(-48.0..=48.0).contains(&pitch))
            {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_ZONE,
                    format!(
                        "sample map '{}' has a zone with an invalid key, velocity, gain, pan, or pitch value",
                        map.id
                    ),
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn prepare_sample_assets(
    assets: &SampleAssets,
    context: &PreparationContext,
) -> Result<PreparedSampleAssets, KernelPreparationError> {
    let mut resolver = ResourceResolver::new(context);
    let mut sources = Vec::with_capacity(assets.sample_sources.len());
    for declaration in &assets.sample_sources {
        let resource = resolver
            .resolve_with_rate_policy(&declaration.resource, false)
            .map_err(|diagnostics| {
                if diagnostics.errors().any(|diagnostic| {
                    diagnostic.error_code() == diagnostics::error_codes::KERNEL_RESOURCE_PATH_ESCAPE
                }) {
                    return KernelPreparationError::from(diagnostics);
                }
                let origin_root = match declaration.resource.origin() {
                    ResourceOrigin::Document => context.document_root(),
                    ResourceOrigin::Package(root) => root,
                };
                let path = origin_root.join(declaration.resource.path());
                let code = if !path.exists() {
                    diagnostics::error_codes::KERNEL_SAMPLE_MISSING_FILE
                } else if diagnostics
                    .errors()
                    .any(|diagnostic| diagnostic.message().contains("unsupported format"))
                {
                    diagnostics::error_codes::KERNEL_SAMPLE_UNSUPPORTED_FORMAT
                } else {
                    diagnostics::error_codes::KERNEL_RESOURCE_LOAD_FAILED
                };
                sample_preparation_error(
                    code,
                    format!(
                        "sample source '{}' at {}: {diagnostics}",
                        declaration.id,
                        path.display()
                    ),
                )
            })?;
        let frame_count = resource.sample().frame_count() as u64;
        let frames_per_ms = resource.sample().sample_rate_hz() as f64 / 1000.0;
        for region in &declaration.regions {
            if region.end_frame > frame_count {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_REGION,
                    format!(
                        "sample source '{}' region '{}' ends at frame {}, beyond source length {}",
                        declaration.id, region.id, region.end_frame, frame_count
                    ),
                ));
            }
            let region_frames = (region.end_frame - region.start_frame) as f64;
            let fade_in_frames = region.fade_in_ms.unwrap_or(0.0) * frames_per_ms;
            let fade_out_frames = region.fade_out_ms.unwrap_or(0.0) * frames_per_ms;
            if fade_in_frames + fade_out_frames > region_frames {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_REGION,
                    format!(
                        "sample source '{}' region '{}' fades exceed its {}-frame window",
                        declaration.id,
                        region.id,
                        region.end_frame - region.start_frame
                    ),
                ));
            }
            if let Some(loop_settings) = &region.loop_settings {
                let loop_frames = (loop_settings.end_frame - loop_settings.start_frame) as f64;
                if loop_settings.crossfade_ms.unwrap_or(0.0) * frames_per_ms > loop_frames * 0.5 {
                    return Err(sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_INVALID_LOOP,
                        format!(
                            "sample source '{}' region '{}' loop crossfade exceeds half the loop window",
                            declaration.id, region.id
                        ),
                    ));
                }
            }
        }
        let mut slice_ids = BTreeSet::new();
        for slice in &declaration.slices {
            if slice.start_frame >= slice.end_frame
                || slice.end_frame > frame_count
                || !slice_ids.insert(slice.id.as_str())
            {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_SLICE,
                    format!(
                        "sample source '{}' has invalid or duplicate slice '{}'",
                        declaration.id, slice.id
                    ),
                ));
            }
        }
        let mut cue_ids = BTreeSet::new();
        if declaration
            .cues
            .iter()
            .any(|cue| cue.frame >= frame_count || !cue_ids.insert(cue.id.as_str()))
        {
            return Err(sample_preparation_error(
                diagnostics::error_codes::KERNEL_SAMPLE_INVALID_TIMING,
                format!(
                    "sample source '{}' has a duplicate or out-of-bounds cue",
                    declaration.id
                ),
            ));
        }
        if let Some(analysis) = &declaration.analysis {
            if analysis.tempo_bpm.is_some_and(|tempo| tempo <= 0.0)
                || analysis
                    .confidence
                    .is_some_and(|confidence| !(0.0..=1.0).contains(&confidence))
            {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_TIMING,
                    format!(
                        "sample source '{}' has invalid tempo or analysis confidence",
                        declaration.id
                    ),
                ));
            }
            if let Some(grid) = &analysis.beat_grid
                && ([&grid.beats, &grid.downbeats].into_iter().any(|markers| {
                    markers.iter().any(|frame| *frame >= frame_count)
                        || markers.windows(2).any(|pair| pair[0] >= pair[1])
                }) || grid
                    .downbeats
                    .iter()
                    .any(|frame| grid.beats.binary_search(frame).is_err()))
            {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_TIMING,
                    format!(
                        "sample source '{}' has an invalid explicit beat grid",
                        declaration.id
                    ),
                ));
            }
        }
        sources.push(PreparedSampleSource {
            declaration: declaration.clone(),
            resource,
        });
    }
    let mut regions = BTreeMap::new();
    for (source_index, source) in sources.iter().enumerate() {
        for (region_index, region) in source.declaration.regions.iter().enumerate() {
            let qualified = format!("{}.{}", source.id(), region.id);
            if regions
                .insert(qualified.clone(), (source_index, region_index))
                .is_some()
            {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_REGION,
                    format!("duplicate prepared sample region '{qualified}'"),
                ));
            }
        }
    }
    let mut prepared_maps = Vec::with_capacity(assets.sample_maps.len());
    let mut map_indices = BTreeMap::new();
    for map in &assets.sample_maps {
        if map.selection_mode.as_deref().is_some_and(|mode| {
            !matches!(
                mode,
                "first_match" | "round_robin" | "random_weighted" | "round_robin_then_random"
            )
        }) {
            return Err(sample_preparation_error(
                diagnostics::error_codes::KERNEL_SAMPLE_UNSUPPORTED_MODE,
                format!("sample map '{}' has unsupported selection mode", map.id),
            ));
        }
        let mut zones: Vec<PreparedSampleZone> = Vec::with_capacity(map.zones.len());
        for zone in &map.zones {
            let Some(&(source_index, region_index)) = regions.get(&zone.region) else {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_ZONE,
                    format!(
                        "sample map '{}' zone references unknown region '{}'",
                        map.id, zone.region
                    ),
                ));
            };
            if map.selection_mode.is_none()
                && zones.iter().any(|prior| {
                    zone.key_range[0] <= prior.declaration.key_range[1]
                        && prior.declaration.key_range[0] <= zone.key_range[1]
                        && zone.velocity_range[0] <= prior.declaration.velocity_range[1]
                        && prior.declaration.velocity_range[0] <= zone.velocity_range[1]
                })
            {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_ZONE,
                    format!(
                        "sample map '{}' has overlapping zones without a selection mode",
                        map.id
                    ),
                ));
            }
            let source = &sources[source_index];
            let mut effective_region = source.declaration.regions[region_index].clone();
            if let Some(window) = &zone.region_override {
                if window.start_frame < effective_region.start_frame
                    || window.start_frame >= window.end_frame
                    || window.end_frame > effective_region.end_frame
                    || effective_region
                        .loop_settings
                        .as_ref()
                        .is_some_and(|loop_settings| {
                            loop_settings.start_frame < window.start_frame
                                || loop_settings.end_frame > window.end_frame
                        })
                {
                    return Err(sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_INVALID_ZONE,
                        format!(
                            "sample map '{}' zone '{}' has a region window outside '{}' or its loop",
                            map.id,
                            zone.id.as_deref().unwrap_or(&zone.region),
                            zone.region
                        ),
                    ));
                }
                let frames_per_ms = f64::from(source.sample().sample_rate_hz()) / 1_000.0;
                let fade_frames = (effective_region.fade_in_ms.unwrap_or(0.0)
                    + effective_region.fade_out_ms.unwrap_or(0.0))
                    * frames_per_ms;
                if fade_frames > (window.end_frame - window.start_frame) as f64 {
                    return Err(sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_INVALID_ZONE,
                        format!(
                            "sample map '{}' zone '{}' has a region window shorter than its inherited fades",
                            map.id,
                            zone.id.as_deref().unwrap_or(&zone.region)
                        ),
                    ));
                }
                effective_region.start_frame = window.start_frame;
                effective_region.end_frame = window.end_frame;
            }
            zones.push(PreparedSampleZone {
                declaration: zone.clone(),
                effective_region,
                source_index,
                region_index,
            });
        }
        if map_indices
            .insert(map.id.clone(), prepared_maps.len())
            .is_some()
        {
            return Err(sample_preparation_error(
                diagnostics::error_codes::KERNEL_SAMPLE_INVALID_ZONE,
                format!("duplicate sample map id '{}'", map.id),
            ));
        }
        let key_candidates: [Box<[usize]>; 128] = std::array::from_fn(|note| {
            zones
                .iter()
                .enumerate()
                .filter(|(_, zone)| {
                    zone.declaration.key_range[0] <= note as u8
                        && note as u8 <= zone.declaration.key_range[1]
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>()
                .into_boxed_slice()
        });
        prepared_maps.push(PreparedSampleMap {
            declaration: map.clone(),
            zones,
            key_candidates: Arc::new(key_candidates),
        });
    }
    Ok(PreparedSampleAssets {
        sources,
        maps: assets.sample_maps.clone(),
        prepared_maps,
        map_indices,
    })
}
