use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::builtins::module_kind::ModuleKind;
use crate::builtins::module_types;
use crate::compiled_patch::{
    self, CompileError, CompiledConstruction, CompiledNodeData, CompiledPatch,
    CompiledPolyOutputAccumulator, CompiledPolyRegion, CompiledPolyVoiceStorage, CompiledPortSpan,
    CompiledResourceHandles, CompiledRootPort, CompiledSampleZone, ImpulseResponseResourceHandle,
    RootBusPlan, SampleInterpolation, SampleMapKeyLookup, SampleResourceHandle,
    SampleSelectionMode,
};
use crate::diagnostics::{self, Diagnostic, Severity};
use crate::graph::{Cable, Graph, ModuleId, ModuleNode, PortDirection, PortRef, SignalType};
use crate::kernel::document::{
    KernelPatch, SampleAssets, SampleMap, SampleRegion, SampleSlice, SampleSource, SampleZone,
};
use crate::kernel::flatten::{FlattenedGraph, FlattenedPolyRegion};
use crate::kernel::latency::LatencyPlan;
use crate::kernel::{
    DefinitionRegistry, GraphDefinition, PortMetadata, ResourceKind, ResourceOrigin, ResourceRef,
    StaticArg, StaticValue,
};
use crate::module_reference::MacroRoots;
#[cfg(test)]
use crate::patch::{self, ParameterValue, PatchDocument};
use crate::patch::{PresetDocument, RenderSettings};
use crate::render_settings::{RealtimeRenderSettings, SampleRate};
use crate::sample::LoadedSample;
#[cfg(test)]
use crate::sample::{self, PreparedSamplerAssets, SampleLoadError};

const KERNEL_COMPENSATION_EDGE_PREFIX: &str = "compensation::edge::";
const KERNEL_COMPENSATION_ROOT_PREFIX: &str = "compensation::root::";

#[derive(Clone, Debug, PartialEq)]
pub struct PreparationContext {
    document_root: PathBuf,
    sample_rate_hz: f64,
    macro_roots: MacroRoots,
    selected_samples: BTreeMap<PathBuf, Arc<crate::sample_snapshot::SampleSnapshot>>,
}

// Both constructors admit only finite clocks (legacy zero is rejected by preparation).
impl Eq for PreparationContext {}

impl PreparationContext {
    pub fn new(document_root: impl Into<PathBuf>, sample_rate_hz: u32) -> Self {
        Self {
            document_root: document_root.into(),
            sample_rate_hz: f64::from(sample_rate_hz),
            macro_roots: MacroRoots::new(),
            selected_samples: BTreeMap::new(),
        }
    }

    pub fn new_realtime(document_root: impl Into<PathBuf>, sample_rate: SampleRate) -> Self {
        Self {
            document_root: document_root.into(),
            sample_rate_hz: sample_rate.hz(),
            macro_roots: MacroRoots::new(),
            selected_samples: BTreeMap::new(),
        }
    }

    pub fn with_macro_roots(mut self, macro_roots: MacroRoots) -> Self {
        self.macro_roots = macro_roots;
        self
    }

    pub fn with_selected_samples(
        mut self,
        samples: impl IntoIterator<Item = Arc<crate::sample_snapshot::SampleSnapshot>>,
    ) -> Self {
        self.selected_samples
            .retain(|path, sample| path != Path::new(sample.resource_id()));
        self.selected_samples.extend(
            samples
                .into_iter()
                .map(|sample| (PathBuf::from(sample.resource_id()), sample)),
        );
        self
    }

    /// Borrow immutable selected owners when deriving a narrower native resource
    /// set. Cloning an owner shares encoded/decoded storage; it never rereads files.
    pub fn selected_samples(
        &self,
    ) -> impl Iterator<Item = &Arc<crate::sample_snapshot::SampleSnapshot>> {
        self.selected_samples
            .iter()
            .filter(|(path, sample)| path.as_path() == Path::new(sample.resource_id()))
            .map(|(_, sample)| sample)
    }

    /// Trusted native owners may bind a document path to verified immutable
    /// bytes. Ordinary contexts retain their existing filesystem resolution.
    pub fn with_sample_resources(
        mut self,
        samples: impl IntoIterator<Item = (PathBuf, Arc<crate::sample_snapshot::SampleSnapshot>)>,
    ) -> Self {
        self.selected_samples = samples.into_iter().collect();
        self
    }
    pub fn sample_resources(
        &self,
    ) -> impl Iterator<Item = (&Path, &Arc<crate::sample_snapshot::SampleSnapshot>)> {
        self.selected_samples
            .iter()
            .map(|(path, sample)| (path.as_path(), sample))
    }
    pub fn without_sample_aliases(mut self) -> Self {
        self.selected_samples
            .retain(|path, sample| path == Path::new(sample.resource_id()));
        self
    }

    pub fn with_sample_rate(mut self, sample_rate: SampleRate) -> Self {
        self.sample_rate_hz = sample_rate.hz();
        self
    }

    pub fn document_root(&self) -> &Path {
        &self.document_root
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn macro_roots(&self) -> &MacroRoots {
        &self.macro_roots
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedResource {
    kind: ResourceKind,
    canonical_path: PathBuf,
    sample: Arc<LoadedSample>,
}

impl ResolvedResource {
    pub fn kind(&self) -> ResourceKind {
        self.kind
    }

    pub fn canonical_path(&self) -> &Path {
        &self.canonical_path
    }

    pub fn sample(&self) -> &LoadedSample {
        &self.sample
    }

    fn shared_sample(&self) -> Arc<LoadedSample> {
        Arc::clone(&self.sample)
    }

    #[cfg(test)]
    fn shares_data_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sample, &other.sample)
    }
}

pub struct ResourceResolver<'a> {
    context: &'a PreparationContext,
    loaded: BTreeMap<(PathBuf, u64, bool), Arc<LoadedSample>>,
}

impl<'a> ResourceResolver<'a> {
    pub fn new(context: &'a PreparationContext) -> Self {
        Self {
            context,
            loaded: BTreeMap::new(),
        }
    }

    pub fn loaded_resource_count(&self) -> usize {
        self.loaded.len()
    }

    pub fn resolve(
        &mut self,
        reference: &ResourceRef,
    ) -> Result<ResolvedResource, diagnostics::Diagnostics> {
        self.resolve_with_rate_policy(reference, true)
    }

    fn resolve_with_rate_policy(
        &mut self,
        reference: &ResourceRef,
        require_matching_rate: bool,
    ) -> Result<ResolvedResource, diagnostics::Diagnostics> {
        if reference.path().is_absolute()
            || reference
                .path()
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(resource_path_escape(reference, None));
        }

        if matches!(reference.origin(), ResourceOrigin::Document)
            && (is_selected_reference(reference.path())
                || self.context.selected_samples.contains_key(reference.path()))
        {
            let snapshot = self
                .context
                .selected_samples
                .get(reference.path())
                .ok_or_else(|| {
                    resource_load_failed(
                        reference,
                        reference.path(),
                        "selected sample authority is unavailable",
                    )
                })?;
            if is_selected_reference(reference.path())
                && reference.path() != Path::new(snapshot.resource_id())
            {
                return Err(resource_load_failed(
                    reference,
                    reference.path(),
                    "selected content identity does not match its path",
                ));
            }
            if reference.kind() != ResourceKind::Sample {
                return Err(resource_load_failed(
                    reference,
                    reference.path(),
                    "selected content is a sample",
                ));
            }
            if require_matching_rate
                && f64::from(snapshot.sample().sample_rate_hz()) != self.context.sample_rate_hz()
            {
                return Err(resource_load_failed(
                    reference,
                    reference.path(),
                    "selected sample rate does not match render rate",
                ));
            }
            let key = (
                reference.path().to_owned(),
                self.context.sample_rate_hz().to_bits(),
                require_matching_rate,
            );
            let sample = Arc::clone(
                self.loaded
                    .entry(key)
                    .or_insert_with(|| snapshot.shared_sample()),
            );
            return Ok(ResolvedResource {
                kind: reference.kind(),
                canonical_path: reference.path().to_owned(),
                sample,
            });
        }

        let origin_root = match reference.origin() {
            ResourceOrigin::Document => self.context.document_root(),
            ResourceOrigin::Package(root) => root,
        };
        let canonical_root = origin_root.canonicalize().map_err(|error| {
            resource_load_failed(
                reference,
                origin_root,
                format!("failed to resolve resource root: {error}"),
            )
        })?;
        let joined = canonical_root.join(reference.path());
        let canonical_path = joined.canonicalize().map_err(|error| {
            resource_load_failed(
                reference,
                &joined,
                format!("failed to resolve resource path: {error}"),
            )
        })?;
        if !canonical_path.starts_with(&canonical_root) {
            return Err(resource_path_escape(reference, Some(&canonical_path)));
        }

        let key = (
            canonical_path.clone(),
            self.context.sample_rate_hz().to_bits(),
            require_matching_rate,
        );
        let sample = if let Some(sample) = self.loaded.get(&key) {
            Arc::clone(sample)
        } else {
            let loaded = crate::audio_loading::load_pcm_wav_any_rate(&canonical_path)
                .and_then(|loaded| {
                    if require_matching_rate
                        && f64::from(loaded.sample_rate_hz()) != self.context.sample_rate_hz()
                    {
                        Err(format!(
                            "sample-rate mismatch: asset is {} Hz, render is {} Hz",
                            loaded.sample_rate_hz(),
                            self.context.sample_rate_hz()
                        ))
                    } else {
                        Ok(loaded)
                    }
                })
                .map_err(|message| resource_load_failed(reference, &canonical_path, message))?;
            let sample = Arc::new(LoadedSample::from_loaded_audio(loaded));
            self.loaded.insert(key, Arc::clone(&sample));
            sample
        };

        Ok(ResolvedResource {
            kind: reference.kind(),
            canonical_path,
            sample,
        })
    }
}

fn is_selected_reference(path: &Path) -> bool {
    path.to_str()
        .and_then(|path| path.strip_prefix("selected/"))
        .and_then(|name| name.strip_suffix(".wav"))
        .is_some_and(|hash| {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
}

fn resource_path_escape(
    reference: &ResourceRef,
    canonical_path: Option<&Path>,
) -> diagnostics::Diagnostics {
    let actual = canonical_path.unwrap_or_else(|| reference.path());
    Diagnostic::new(
        diagnostics::error_codes::KERNEL_RESOURCE_PATH_ESCAPE,
        Severity::Error,
        format!(
            "resource path '{}' escapes its authoring root",
            reference.path().display()
        ),
    )
    .with_expected("a relative canonical path beneath the authoring root")
    .with_actual(actual.display().to_string())
    .into()
}

fn resource_load_failed(
    reference: &ResourceRef,
    path: &Path,
    message: impl fmt::Display,
) -> diagnostics::Diagnostics {
    Diagnostic::new(
        diagnostics::error_codes::KERNEL_RESOURCE_LOAD_FAILED,
        Severity::Error,
        format!(
            "failed to load {} resource '{}' at {}: {message}",
            reference.kind(),
            reference.path().display(),
            path.display()
        ),
    )
    .with_actual(path.display().to_string())
    .into()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostBuses {
    inputs: BTreeMap<String, usize>,
    outputs: BTreeMap<String, usize>,
}

impl HostBuses {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_input(mut self, name: impl Into<String>, channel_count: usize) -> Self {
        self.inputs.insert(name.into(), channel_count);
        self
    }

    pub fn with_output(mut self, name: impl Into<String>, channel_count: usize) -> Self {
        self.outputs.insert(name.into(), channel_count);
        self
    }
}

#[derive(Debug)]
#[cfg(test)]
pub(crate) enum PreparationError {
    Load(patch::PatchLoadError),
    Schema(patch::PatchValidationError),
    Graph(crate::graph::GraphValidationError),
    Assets(SampleLoadError),
    Compile(CompileError),
}

#[derive(Clone, Debug, PartialEq)]
pub struct KernelPreparationError {
    diagnostics: diagnostics::Diagnostics,
}

impl KernelPreparationError {
    pub fn diagnostics(&self) -> &diagnostics::Diagnostics {
        &self.diagnostics
    }

    pub fn to_diagnostics(&self) -> diagnostics::Diagnostics {
        self.diagnostics.clone()
    }
}

impl From<diagnostics::Diagnostics> for KernelPreparationError {
    fn from(diagnostics: diagnostics::Diagnostics) -> Self {
        Self { diagnostics }
    }
}

impl fmt::Display for KernelPreparationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "kernel preparation failed: {}", self.diagnostics)
    }
}

impl std::error::Error for KernelPreparationError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg(test)]
pub(crate) struct PreparationDiagnostics {
    messages: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg(test)]
pub(crate) struct PreparedInstrument {
    patch_doc: PatchDocument,
    resolved_parameters: BTreeMap<String, BTreeMap<String, ParameterValue>>,
    graph: Graph,
    compiled_patch: CompiledPatch,
    sampler_assets: PreparedSamplerAssets,
    diagnostics: PreparationDiagnostics,
}

/// Prepared result for the unified kernel front end. It retains the flattened
/// graph and latency plan for inspection and executes through channel-aware
/// compiled spans while legacy callers continue to use the adapter.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedKernelInstrument {
    sample_assets: PreparedSampleAssets,
    flattened_graph: FlattenedGraph,
    latency_plan: LatencyPlan,
    sample_rate_hz: f64,
    latency_contributors: Vec<PreparedLatencyContributor>,
    compensation_metadata: Vec<PreparedCompensationMetadata>,
    graph: Graph,
    compiled_patch: CompiledPatch,
}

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
    resource: ResolvedResource,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedSampleMap {
    declaration: SampleMap,
    zones: Vec<PreparedSampleZone>,
    key_candidates: SampleMapKeyLookup,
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

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedNodeMetadata {
    id: String,
    definition: String,
    ports: Vec<PortMetadata>,
}

/// A module contributing nonzero latency to a prepared kernel graph.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PreparedLatencyContributor {
    pub node_id: String,
    pub definition: String,
    pub region_path: Option<String>,
    pub own_samples: u32,
    pub accumulated_samples: u32,
    pub on_critical_path: bool,
}

/// Summary of an inserted latency compensation delay.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PreparedCompensationSummary {
    pub region_path: Option<String>,
    pub source: String,
    pub destination: Option<String>,
    pub root_port: Option<String>,
    pub samples: u32,
}

/// Structured latency attribution report for a prepared instrument.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PreparedLatencyReport {
    pub total_samples: u32,
    pub sample_rate_hz: f64,
    pub contributors: Vec<PreparedLatencyContributor>,
    pub compensations: Vec<PreparedCompensationSummary>,
}

/// A compiler-inserted audio delay exposed for prepared-graph inspection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedCompensationMetadata {
    region_path: Option<String>,
    source: crate::kernel::PortRef,
    destination: Option<crate::kernel::PortRef>,
    root_port: Option<String>,
    samples: u32,
}

impl PreparedCompensationMetadata {
    /// The containing poly region, or `None` for the root graph.
    pub fn region_path(&self) -> Option<&str> {
        self.region_path.as_deref()
    }

    pub fn source(&self) -> &crate::kernel::PortRef {
        &self.source
    }

    pub fn destination(&self) -> Option<&crate::kernel::PortRef> {
        self.destination.as_ref()
    }

    pub fn root_port(&self) -> Option<&str> {
        self.root_port.as_deref()
    }

    pub fn samples(&self) -> u32 {
        self.samples
    }
}

impl PreparedNodeMetadata {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn definition(&self) -> &str {
        &self.definition
    }

    pub fn ports(&self) -> &[PortMetadata] {
        &self.ports
    }
}

impl PreparedKernelInstrument {
    pub fn sample_assets(&self) -> &PreparedSampleAssets {
        &self.sample_assets
    }

    pub fn flattened_graph(&self) -> &FlattenedGraph {
        &self.flattened_graph
    }

    pub fn latency_plan(&self) -> &LatencyPlan {
        &self.latency_plan
    }

    pub fn total_latency_samples(&self) -> u32 {
        self.latency_plan.root_latency()
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub fn compiled_patch(&self) -> &CompiledPatch {
        &self.compiled_patch
    }

    /// Resolved root ports, expressed in the same schema as declaration
    /// discovery. Static channel references have become literal counts.
    pub fn root_port_metadata(&self) -> Vec<PortMetadata> {
        self.flattened_graph
            .root_ports()
            .iter()
            .map(PortMetadata::resolved)
            .collect()
    }

    /// Includes compiler-generated nodes such as control-to-audio promotion.
    pub fn node_metadata(&self) -> Vec<PreparedNodeMetadata> {
        let mut nodes = Vec::new();
        collect_prepared_node_metadata(&self.flattened_graph, &self.compiled_patch, "", &mut nodes);
        nodes
    }

    /// Reports where audio compensation was inserted during preparation.
    pub fn compensation_metadata(&self) -> &[PreparedCompensationMetadata] {
        &self.compensation_metadata
    }

    /// Returns structured latency attribution and compensation summaries.
    pub fn latency_report(&self) -> PreparedLatencyReport {
        let compensations = self
            .compensation_metadata
            .iter()
            .map(|entry| PreparedCompensationSummary {
                region_path: entry.region_path.clone(),
                source: format!("{}.{}", entry.source.node().as_str(), entry.source.port()),
                destination: entry
                    .destination
                    .as_ref()
                    .map(|dest| format!("{}.{}", dest.node().as_str(), dest.port())),
                root_port: entry.root_port.clone(),
                samples: entry.samples,
            })
            .collect();
        PreparedLatencyReport {
            total_samples: self.latency_plan.root_latency(),
            sample_rate_hz: self.sample_rate_hz,
            contributors: self.latency_contributors.clone(),
            compensations,
        }
    }
}

fn append_latency_contributors(
    flattened: &FlattenedGraph,
    plan: &LatencyPlan,
    region_path: Option<&str>,
    parent_critical: bool,
    contributors: &mut Vec<PreparedLatencyContributor>,
) {
    let nodes = flattened
        .nodes()
        .iter()
        .map(|node| (node.id().as_str(), node))
        .collect::<BTreeMap<_, _>>();
    for entry in plan.node_latencies() {
        if entry.own_samples() == 0 {
            continue;
        }
        let Some(node) = nodes.get(entry.node_id().as_str()) else {
            continue;
        };
        if node.definition() == crate::kernel::POLY_DEFINITION {
            continue;
        }
        contributors.push(PreparedLatencyContributor {
            node_id: entry.node_id().as_str().to_string(),
            definition: node.definition().to_string(),
            region_path: region_path.map(str::to_string),
            own_samples: entry.own_samples(),
            accumulated_samples: entry.output_samples(),
            on_critical_path: parent_critical && entry.on_critical_path(),
        });
    }
}

fn append_compensation_metadata(
    plan: &LatencyPlan,
    region_path: Option<&str>,
    reports: &mut Vec<PreparedCompensationMetadata>,
) {
    reports.extend(
        plan.compensations()
            .iter()
            .map(|compensation| PreparedCompensationMetadata {
                region_path: region_path.map(str::to_string),
                source: compensation.connection().source().clone(),
                destination: Some(compensation.connection().destination().clone()),
                root_port: None,
                samples: compensation.samples(),
            }),
    );
    reports.extend(plan.root_compensations().iter().map(|compensation| {
        PreparedCompensationMetadata {
            region_path: region_path.map(str::to_string),
            source: compensation.source().clone(),
            destination: None,
            root_port: Some(compensation.root_port().to_string()),
            samples: compensation.samples(),
        }
    }));
}

fn collect_prepared_node_metadata(
    flattened: &FlattenedGraph,
    compiled: &CompiledPatch,
    prefix: &str,
    nodes: &mut Vec<PreparedNodeMetadata>,
) {
    nodes.extend(flattened.nodes().iter().map(|node| PreparedNodeMetadata {
        id: format!("{prefix}{}", node.id().as_str()),
        definition: node.definition().to_string(),
        ports: node.ports().iter().map(PortMetadata::resolved).collect(),
    }));
    for region in compiled.poly_regions() {
        let child_prefix = format!("{prefix}{}::", region.node_id());
        collect_prepared_node_metadata(
            region.flattened_voice(),
            region.child_patch(),
            &child_prefix,
            nodes,
        );
    }
}

#[cfg(test)]
impl PreparedInstrument {
    pub(crate) fn new(
        patch_doc: PatchDocument,
        resolved_parameters: BTreeMap<String, BTreeMap<String, ParameterValue>>,
        graph: Graph,
        compiled_patch: CompiledPatch,
        sampler_assets: PreparedSamplerAssets,
        diagnostics: PreparationDiagnostics,
    ) -> Self {
        Self {
            patch_doc,
            resolved_parameters,
            graph,
            compiled_patch,
            sampler_assets,
            diagnostics,
        }
    }

    pub(crate) fn patch_doc(&self) -> &PatchDocument {
        &self.patch_doc
    }

    #[allow(dead_code)]
    pub(crate) fn resolved_parameters(
        &self,
    ) -> &BTreeMap<String, BTreeMap<String, ParameterValue>> {
        &self.resolved_parameters
    }

    pub(crate) fn graph(&self) -> &Graph {
        &self.graph
    }

    pub(crate) fn compiled_patch(&self) -> &CompiledPatch {
        &self.compiled_patch
    }

    pub(crate) fn sampler_assets(&self) -> &PreparedSamplerAssets {
        &self.sampler_assets
    }

    #[allow(dead_code)]
    pub(crate) fn diagnostics(&self) -> &PreparationDiagnostics {
        &self.diagnostics
    }
}

#[cfg(test)]
impl PreparationDiagnostics {
    #[allow(dead_code)]
    pub(crate) fn messages(&self) -> &[String] {
        &self.messages
    }
}

#[cfg(test)]
pub(crate) fn prepare_instrument_file(
    path: impl AsRef<Path>,
) -> Result<PreparedInstrument, PreparationError> {
    let path = path.as_ref();
    let patch_doc = load_patch_document(path)?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));

    prepare_instrument_document(patch_doc, base_dir)
}

/// Prepare an already-loaded kernel patch with render settings supplied by the
/// host. Legacy file preparation remains separate until examples, presets,
/// assets, and FFI callers migrate to the kernel document shape.
pub fn prepare_kernel_patch(
    patch: &KernelPatch,
    render_settings: &RenderSettings,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    if !patch.sample_assets().sample_sources.is_empty()
        || !patch.sample_assets().sample_maps.is_empty()
    {
        return Err(sample_preparation_error(
            diagnostics::error_codes::KERNEL_SAMPLE_CONTEXT_REQUIRED,
            "sample assets require a preparation context with a document root",
        ));
    }
    validate_sample_declarations(patch.sample_assets())?;
    validate_sample_module_options(patch)?;
    prepare_kernel_graph(patch.root(), patch.registry(), render_settings)
}

pub fn prepare_kernel_patch_with_preset(
    patch: &KernelPatch,
    preset: &PresetDocument,
    render_settings: &RenderSettings,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    let applied = patch
        .apply_preset(preset)
        .map_err(KernelPreparationError::from)?;
    prepare_kernel_patch(&applied, render_settings)
}

pub fn prepare_kernel_patch_with_preset_and_context(
    patch: &KernelPatch,
    preset: &PresetDocument,
    render_settings: &RenderSettings,
    context: &PreparationContext,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    let applied = patch
        .apply_preset(preset)
        .map_err(KernelPreparationError::from)?;
    prepare_kernel_patch_with_context(&applied, render_settings, context)
}

pub fn prepare_kernel_patch_with_context(
    patch: &KernelPatch,
    render_settings: &RenderSettings,
    context: &PreparationContext,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    validate_sample_declarations(patch.sample_assets())?;
    validate_sample_module_options(patch)?;
    let buses = default_kernel_output_buses(patch.root());
    prepare_kernel_graph_with_buses_internal(
        patch.root(),
        patch.registry(),
        render_settings,
        &buses,
        Some(context),
        false,
        Some(patch.sample_assets()),
    )
}

/// Prepare with one exact validated host clock; integer authored input remains separate.
pub fn prepare_kernel_patch_realtime_with_context(
    patch: &KernelPatch,
    render_settings: &RealtimeRenderSettings,
    context: &PreparationContext,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    validate_sample_declarations(patch.sample_assets())?;
    validate_sample_module_options(patch)?;
    let buses = default_kernel_output_buses(patch.root());
    prepare_kernel_graph_with_buses_realtime_internal(
        patch.root(),
        patch.registry(),
        render_settings,
        &buses,
        Some(context),
        false,
        Some(patch.sample_assets()),
    )
}

fn sample_preparation_error(
    code: &'static str,
    message: impl Into<String>,
) -> KernelPreparationError {
    diagnostics::Diagnostics::from(Diagnostic::new(code, Severity::Error, message.into())).into()
}

fn validate_sample_module_options(patch: &KernelPatch) -> Result<(), KernelPreparationError> {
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

fn validate_sample_declarations(assets: &SampleAssets) -> Result<(), KernelPreparationError> {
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

fn prepare_sample_assets(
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

/// Validate, flatten, latency-balance, lower, and compile a kernel root using
/// the supplied definition registry.
pub fn prepare_kernel_graph(
    root: &GraphDefinition,
    registry: &DefinitionRegistry,
    render_settings: &RenderSettings,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    let default_buses = default_kernel_output_buses(root);
    prepare_kernel_graph_with_buses(root, registry, render_settings, &default_buses)
}

fn default_kernel_output_buses(root: &GraphDefinition) -> HostBuses {
    HostBuses {
        inputs: BTreeMap::new(),
        outputs: root
            .ports()
            .iter()
            .filter(|port| port.direction() == PortDirection::Output)
            .filter_map(|port| match port.channels() {
                crate::kernel::ChannelCount::Literal(channels) => {
                    Some((port.name().to_string(), *channels as usize))
                }
                crate::kernel::ChannelCount::Param(_) => None,
            })
            .collect(),
    }
}

pub fn prepare_kernel_graph_with_buses(
    root: &GraphDefinition,
    registry: &DefinitionRegistry,
    render_settings: &RenderSettings,
    host_buses: &HostBuses,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    prepare_kernel_graph_with_buses_internal(
        root,
        registry,
        render_settings,
        host_buses,
        None,
        false,
        None,
    )
}

pub fn prepare_kernel_graph_with_buses_and_context(
    root: &GraphDefinition,
    registry: &DefinitionRegistry,
    render_settings: &RenderSettings,
    host_buses: &HostBuses,
    context: &PreparationContext,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    prepare_kernel_graph_with_buses_internal(
        root,
        registry,
        render_settings,
        host_buses,
        Some(context),
        false,
        None,
    )
}

/// A planar host discovers event root outputs but cannot bind them to float
/// buffers. Bind those outputs internally after package resolution and flattening.
pub fn prepare_kernel_patch_for_planar_host_with_context(
    patch: &KernelPatch,
    render_settings: &RenderSettings,
    host_buses: &HostBuses,
    context: &PreparationContext,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    validate_sample_declarations(patch.sample_assets())?;
    validate_sample_module_options(patch)?;
    prepare_kernel_graph_with_buses_internal(
        patch.root(),
        patch.registry(),
        render_settings,
        host_buses,
        Some(context),
        true,
        Some(patch.sample_assets()),
    )
}

/// Prepare the planar host layout with one admitted, unrounded realtime clock.
pub fn prepare_kernel_patch_realtime_for_planar_host_with_context(
    patch: &KernelPatch,
    render_settings: &RealtimeRenderSettings,
    host_buses: &HostBuses,
    context: &PreparationContext,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    validate_sample_declarations(patch.sample_assets())?;
    validate_sample_module_options(patch)?;
    prepare_kernel_graph_with_buses_realtime_internal(
        patch.root(),
        patch.registry(),
        render_settings,
        host_buses,
        Some(context),
        true,
        Some(patch.sample_assets()),
    )
}

fn prepare_kernel_graph_with_buses_internal(
    root: &GraphDefinition,
    registry: &DefinitionRegistry,
    render_settings: &RenderSettings,
    host_buses: &HostBuses,
    context: Option<&PreparationContext>,
    bind_event_outputs: bool,
    authored_assets: Option<&SampleAssets>,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    let settings = RealtimeRenderSettings::try_from(render_settings).map_err(|error| {
        sample_preparation_error(
            diagnostics::error_codes::VALIDATION_INVALID_VALUE,
            error.to_string(),
        )
    })?;
    prepare_kernel_graph_with_buses_realtime_internal(
        root,
        registry,
        &settings,
        host_buses,
        context,
        bind_event_outputs,
        authored_assets,
    )
}

fn prepare_kernel_graph_with_buses_realtime_internal(
    root: &GraphDefinition,
    registry: &DefinitionRegistry,
    render_settings: &RealtimeRenderSettings,
    host_buses: &HostBuses,
    context: Option<&PreparationContext>,
    bind_event_outputs: bool,
    authored_assets: Option<&SampleAssets>,
) -> Result<PreparedKernelInstrument, KernelPreparationError> {
    if context
        .is_some_and(|context| context.sample_rate_hz() != render_settings.sample_rate_hz.hz())
    {
        return Err(sample_preparation_error(
            diagnostics::error_codes::VALIDATION_INVALID_VALUE,
            "preparation context sample rate does not match render configuration",
        ));
    }
    let (resolved_root, mut resolved_registry, package_assets) = match context {
        Some(context) => resolve_external_definitions(root, registry, context)?,
        None => (root.clone(), registry.clone(), SampleAssets::default()),
    };
    let mut declarations = authored_assets.cloned().unwrap_or_default();
    declarations
        .sample_sources
        .extend(package_assets.sample_sources);
    declarations.sample_maps.extend(package_assets.sample_maps);
    validate_sample_declarations(&declarations)?;
    let sample_assets = match context {
        Some(context) => prepare_sample_assets(&declarations, context)?,
        None => PreparedSampleAssets::default(),
    };
    let validation = resolved_root.validate(&resolved_registry);
    if !validation.is_ok() {
        return Err(validation.diagnostics().clone().into());
    }

    let mut flattened_graph = resolved_root
        .flatten(&resolved_registry)
        .map_err(KernelPreparationError::from)?;
    flattened_graph
        .expand_sample_map_poly_regions(&mut resolved_registry)
        .map_err(KernelPreparationError::from)?;
    let mut host_buses = host_buses.clone();
    if bind_event_outputs {
        for port in flattened_graph.root_ports() {
            if port.direction() == PortDirection::Output && port.signal_type() == SignalType::Event
            {
                host_buses
                    .outputs
                    .insert(port.name().to_string(), port.channels() as usize);
            }
        }
    }
    validate_host_buses(&flattened_graph, &host_buses)?;
    let latency_plan = balance_poly_latencies(
        &mut flattened_graph,
        &mut resolved_registry,
        &mut Vec::new(),
    )?;
    let mut compensation_metadata = Vec::new();
    append_compensation_metadata(&latency_plan, None, &mut compensation_metadata);
    let mut latency_contributors = Vec::new();
    append_latency_contributors(
        &flattened_graph,
        &latency_plan,
        None,
        true,
        &mut latency_contributors,
    );
    let mut resource_resolver = context.map(ResourceResolver::new);
    let resources = match resource_resolver.as_mut() {
        Some(resolver) => resolve_flattened_resources(&flattened_graph, resolver)?,
        None => BTreeMap::new(),
    };
    let lowered = lower_kernel_graph(
        &flattened_graph,
        &latency_plan,
        &resources,
        &sample_assets,
        render_settings.sample_rate_hz,
    )?;
    lowered
        .graph
        .validate()
        .map_err(|error| KernelPreparationError::from(error.to_diagnostics()))?;
    let mut compiled_patch = compiled_patch::compile_with_node_data(
        &lowered.graph,
        render_settings,
        &lowered.node_data,
        &lowered.root_outputs,
    )
    .map_err(|error| {
        KernelPreparationError::from(diagnostics::Diagnostics::from(error.to_diagnostic()))
    })?;
    let root_input_spans = flattened_graph
        .root_ports()
        .iter()
        .filter(|port| port.direction() == PortDirection::Input)
        // An unbound control input uses its compiled default. Reserving a
        // silent host span here would turn that default into zero instead.
        .filter(|port| {
            port.signal_type() != SignalType::Control || host_buses.inputs.contains_key(port.name())
        })
        .map(|port| {
            let span = compiled_patch.reserve_root_input_span(
                port.channels() as usize,
                flattened_graph
                    .root_input_destinations()
                    .get(port.name())
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
            );
            (port.name().to_string(), span)
        })
        .collect::<BTreeMap<_, _>>();
    compiled_patch.set_root_bus_plan(root_bus_plan(
        &flattened_graph,
        &host_buses,
        &root_input_spans,
        &lowered.root_outputs,
        &compiled_patch,
    ));
    let poly_regions = compile_poly_regions(
        &flattened_graph,
        &compiled_patch,
        PolyCompilation {
            registry: &mut resolved_registry,
            render_settings,
            resource_resolver: resource_resolver.as_mut(),
            sample_assets: &sample_assets,
            parent_latency_plan: &latency_plan,
            parent_critical: true,
            compensation_metadata: &mut compensation_metadata,
            latency_contributors: &mut latency_contributors,
        },
    )?;
    compiled_patch.set_poly_regions(poly_regions);

    Ok(PreparedKernelInstrument {
        sample_assets,
        flattened_graph,
        latency_plan,
        sample_rate_hz: render_settings.sample_rate_hz.hz(),
        latency_contributors,
        compensation_metadata,
        graph: lowered.graph,
        compiled_patch,
    })
}

fn resolve_external_definitions(
    root: &GraphDefinition,
    registry: &DefinitionRegistry,
    context: &PreparationContext,
) -> Result<(GraphDefinition, DefinitionRegistry, SampleAssets), KernelPreparationError> {
    let references = std::iter::once(root)
        .chain(registry.definitions())
        .flat_map(|definition| definition.nodes())
        .map(|node| node.definition_ref())
        .filter(|reference| crate::module_reference::is_external_reference(reference))
        .collect::<BTreeSet<_>>();
    if references.is_empty() {
        return Ok((root.clone(), registry.clone(), SampleAssets::default()));
    }

    let packages = references
        .into_iter()
        .map(|reference| {
            crate::module_package::load_referenced_kernel_package(reference, context).map_err(
                |error| {
                    KernelPreparationError::from(diagnostics::Diagnostics::from(
                        error.to_diagnostic(),
                    ))
                },
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    // Package parsers include the canonical builtins in their registry. Bind
    // caller overrides to fresh identities before importing package definitions,
    // while preserving every name authored by the caller or a package.
    let mut occupied = std::iter::once(root.name().to_string())
        .chain(
            registry
                .definitions()
                .map(|definition| definition.name().to_string()),
        )
        .chain(packages.iter().flat_map(|package| {
            package
                .registry()
                .definitions()
                .map(|definition| definition.name().to_string())
        }))
        .collect::<BTreeSet<_>>();
    let mut caller_names = BTreeMap::new();
    for builtin in crate::kernel::builtins::builtin_registry().definitions() {
        if registry
            .get(builtin.name())
            .is_some_and(|caller| caller != builtin)
        {
            let stem = format!("#caller::{}", builtin.name());
            let mut alias = stem.clone();
            let mut suffix = 1;
            while occupied.contains(&alias) {
                alias = format!("{stem}::{suffix}");
                suffix += 1;
            }
            occupied.insert(alias.clone());
            caller_names.insert(builtin.name().to_string(), alias);
        }
    }
    let resolved_root = root.with_scoped_definition_refs(root.name(), &caller_names);
    let mut resolved = DefinitionRegistry::new();
    for definition in registry.definitions() {
        let name = caller_names
            .get(definition.name())
            .map(String::as_str)
            .unwrap_or_else(|| definition.name());
        resolved =
            resolved.with_definition(definition.with_scoped_definition_refs(name, &caller_names));
    }
    let mut sample_assets = SampleAssets::default();
    for package in packages {
        sample_assets
            .sample_sources
            .extend(package.sample_assets().sample_sources.iter().cloned());
        sample_assets
            .sample_maps
            .extend(package.sample_assets().sample_maps.iter().cloned());
        for definition in package.registry().definitions() {
            resolved = resolved.with_definition(definition.clone());
        }
    }
    Ok((resolved_root, resolved, sample_assets))
}

/// Resolve nested voice latency before balancing the enclosing graph. A poly
/// node is structural at render time, but its child audio path contributes
/// real latency to every parent path and feedback cycle containing that node.
fn balance_poly_latencies(
    flattened: &mut FlattenedGraph,
    registry: &mut DefinitionRegistry,
    path: &mut Vec<String>,
) -> Result<LatencyPlan, KernelPreparationError> {
    for region in flattened.poly_regions().to_vec() {
        validate_poly_region_path(&region, path)?;
        let wrapped_name = region.wrapped_definition();
        path.push(wrapped_name.to_string());
        let wrapped = registry
            .get(wrapped_name)
            .expect("validated poly region references an existing definition")
            .clone();
        let mut voice_scope_diagnostics = diagnostics::Diagnostics::new();
        let scoped_voice = wrapped
            .with_voice_intrinsics(&mut voice_scope_diagnostics)
            .ok_or_else(|| KernelPreparationError::from(voice_scope_diagnostics.clone()))?;
        let mut child = scoped_voice
            .flatten(registry)
            .map_err(KernelPreparationError::from)?;
        child
            .expand_sample_map_poly_regions(registry)
            .map_err(KernelPreparationError::from)?;
        let child_plan = balance_poly_latencies(&mut child, registry, path)?;
        path.pop();
        flattened.set_poly_region_latency(region.node_id(), child_plan.root_latency());
    }
    flattened
        .balance_latency()
        .map_err(KernelPreparationError::from)
}

fn validate_poly_region_path(
    region: &FlattenedPolyRegion,
    path: &[String],
) -> Result<(), KernelPreparationError> {
    let code = if path.iter().any(|name| name == region.wrapped_definition()) {
        Some(diagnostics::error_codes::KERNEL_RECURSIVE_DEFINITION)
    } else if path.len() >= crate::kernel::flatten::MAX_FLATTEN_DEPTH {
        Some(diagnostics::error_codes::KERNEL_MAX_DEPTH_EXCEEDED)
    } else {
        None
    };
    if let Some(code) = code {
        return Err(KernelPreparationError::from(
            diagnostics::Diagnostics::from(
                Diagnostic::new(
                    code,
                    Severity::Error,
                    format!(
                        "poly region '{}' cannot expand wrapped definition '{}' after {}",
                        region.node_id().as_str(),
                        region.wrapped_definition(),
                        path.join(" -> ")
                    ),
                )
                .with_module_id(region.node_id().as_str()),
            ),
        ));
    }
    Ok(())
}

fn resolve_flattened_resources(
    flattened: &FlattenedGraph,
    resolver: &mut ResourceResolver<'_>,
) -> Result<BTreeMap<String, CompiledResourceHandles>, KernelPreparationError> {
    let mut by_node = BTreeMap::new();
    for node in flattened.nodes() {
        let mut handles = CompiledResourceHandles::default();
        for value in node.static_args().values() {
            let StaticValue::Resource(reference) = value else {
                continue;
            };
            let resolved = resolver
                .resolve(reference)
                .map_err(KernelPreparationError::from)?;
            match resolved.kind() {
                ResourceKind::Sample => {
                    handles.sample =
                        Some(SampleResourceHandle::from_shared(resolved.shared_sample()));
                }
                ResourceKind::ImpulseResponse => {
                    handles.impulse_response = Some(ImpulseResponseResourceHandle::from_shared(
                        resolved.shared_sample(),
                    ));
                }
            }
        }
        if handles != CompiledResourceHandles::default() {
            by_node.insert(node.id().as_str().to_string(), handles);
        }
    }
    Ok(by_node)
}

fn compile_poly_regions(
    flattened: &FlattenedGraph,
    parent: &CompiledPatch,
    compilation: PolyCompilation<'_, '_>,
) -> Result<Vec<CompiledPolyRegion>, KernelPreparationError> {
    compile_poly_regions_with_path(flattened, parent, compilation, &mut Vec::new(), "")
}

struct PolyCompilation<'work, 'resources> {
    registry: &'work mut DefinitionRegistry,
    render_settings: &'work RealtimeRenderSettings,
    resource_resolver: Option<&'work mut ResourceResolver<'resources>>,
    sample_assets: &'work PreparedSampleAssets,
    parent_latency_plan: &'work LatencyPlan,
    parent_critical: bool,
    compensation_metadata: &'work mut Vec<PreparedCompensationMetadata>,
    latency_contributors: &'work mut Vec<PreparedLatencyContributor>,
}

fn compile_poly_regions_with_path(
    flattened: &FlattenedGraph,
    parent: &CompiledPatch,
    compilation: PolyCompilation<'_, '_>,
    path: &mut Vec<String>,
    location_prefix: &str,
) -> Result<Vec<CompiledPolyRegion>, KernelPreparationError> {
    let PolyCompilation {
        registry,
        render_settings,
        mut resource_resolver,
        sample_assets,
        parent_latency_plan,
        parent_critical,
        compensation_metadata,
        latency_contributors,
    } = compilation;
    let mut compiled_regions = Vec::with_capacity(flattened.poly_regions().len());
    for region in flattened.poly_regions() {
        validate_poly_region_path(region, path)?;
        path.push(region.wrapped_definition().to_string());
        let wrapped = registry
            .get(region.wrapped_definition())
            .expect("validated poly region references an existing definition")
            .clone();
        let mut voice_scope_diagnostics = diagnostics::Diagnostics::new();
        let scoped_voice = wrapped
            .with_voice_intrinsics(&mut voice_scope_diagnostics)
            .ok_or_else(|| KernelPreparationError::from(voice_scope_diagnostics.clone()))?;
        let mut child_flattened = scoped_voice
            .flatten(registry)
            .map_err(KernelPreparationError::from)?;
        child_flattened
            .expand_sample_map_poly_regions(registry)
            .map_err(KernelPreparationError::from)?;
        let latency_plan = balance_poly_latencies(&mut child_flattened, registry, path)?;
        let region_path = format!("{location_prefix}{}", region.node_id().as_str());
        let region_critical = parent_critical
            && parent_latency_plan
                .node_latencies()
                .iter()
                .find(|entry| entry.node_id() == region.node_id())
                .is_some_and(|entry| entry.on_critical_path());
        append_compensation_metadata(&latency_plan, Some(&region_path), compensation_metadata);
        append_latency_contributors(
            &child_flattened,
            &latency_plan,
            Some(&region_path),
            region_critical,
            latency_contributors,
        );
        let resources = match resource_resolver.as_deref_mut() {
            Some(resolver) => resolve_flattened_resources(&child_flattened, resolver)?,
            None => BTreeMap::new(),
        };
        let lowered = lower_kernel_graph(
            &child_flattened,
            &latency_plan,
            &resources,
            sample_assets,
            render_settings.sample_rate_hz,
        )?;
        lowered
            .graph
            .validate()
            .map_err(|error| KernelPreparationError::from(error.to_diagnostics()))?;
        let mut child_patch = compiled_patch::compile_with_node_data(
            &lowered.graph,
            render_settings,
            &lowered.node_data,
            &lowered.root_outputs,
        )
        .map_err(|error| {
            KernelPreparationError::from(diagnostics::Diagnostics::from(error.to_diagnostic()))
        })?;
        if let Some(done) = child_flattened
            .root_ports()
            .iter()
            .find(|port| port.name() == crate::kernel::POLY_DONE_OUTPUT)
        {
            let sources = child_flattened
                .root_output_sources()
                .get(crate::kernel::POLY_DONE_OUTPUT)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let valid_source = sources.len() == 1
                && child_patch.nodes().iter().any(|node| {
                    node.id.as_str() == sources[0].node().as_str()
                        && node
                            .output_port_names
                            .iter()
                            .zip(&node.output_port_types)
                            .any(|(name, signal_type)| {
                                name == sources[0].port() && *signal_type == done.signal_type()
                            })
                });
            if !valid_source {
                return Err(KernelPreparationError::from(
                    diagnostics::Diagnostics::from(
                        Diagnostic::new(
                            diagnostics::error_codes::KERNEL_POLY_MALFORMED_INTERFACE,
                            Severity::Error,
                            format!(
                                "poly region '{}' declares a 'done' output without one resolvable source",
                                region.node_id().as_str()
                            ),
                        )
                        .with_module_id(region.node_id().as_str())
                        .with_suggested_fix(
                            "map 'done' from one child event or control output",
                        ),
                    ),
                ));
            }
        }
        let child_input_spans = child_flattened
            .root_ports()
            .iter()
            .filter(|port| port.direction() == PortDirection::Input)
            .map(|port| {
                let span = child_patch.reserve_root_input_span(
                    port.channels() as usize,
                    child_flattened
                        .root_input_destinations()
                        .get(port.name())
                        .map(Vec::as_slice)
                        .unwrap_or_default(),
                );
                (port.name().to_string(), span)
            })
            .collect::<BTreeMap<_, _>>();
        let child_buses = HostBuses {
            inputs: child_flattened
                .root_ports()
                .iter()
                .filter(|port| port.direction() == PortDirection::Input)
                .map(|port| (port.name().to_string(), port.channels() as usize))
                .collect(),
            outputs: child_flattened
                .root_ports()
                .iter()
                .filter(|port| port.direction() == PortDirection::Output)
                .map(|port| (port.name().to_string(), port.channels() as usize))
                .collect(),
        };
        child_patch.set_root_bus_plan(root_bus_plan(
            &child_flattened,
            &child_buses,
            &child_input_spans,
            &lowered.root_outputs,
            &child_patch,
        ));
        let nested_regions = compile_poly_regions_with_path(
            &child_flattened,
            &child_patch,
            PolyCompilation {
                registry: &mut *registry,
                render_settings,
                resource_resolver: resource_resolver.as_deref_mut(),
                sample_assets,
                parent_latency_plan: &latency_plan,
                parent_critical: region_critical,
                compensation_metadata: &mut *compensation_metadata,
                latency_contributors: &mut *latency_contributors,
            },
            path,
            &format!("{region_path}::"),
        )?;
        path.pop();
        child_patch.set_poly_regions(nested_regions);

        let event_queue_capacity = crate::graph_processor::prepared_event_capacity(
            (render_settings.block_size_frames as usize).saturating_mul(2),
        );
        if let Some((child_id, module_type)) = crate::graph_processor::first_unrenderable_poly_child(
            &child_patch,
            render_settings.block_size_frames as usize,
            event_queue_capacity,
        ) {
            let module_id = if child_id.is_empty() {
                region.node_id().as_str().to_string()
            } else {
                format!(
                    "{}{}{}",
                    region.node_id().as_str(),
                    crate::kernel::NAMESPACE_SEPARATOR,
                    child_id
                )
            };
            let child_label = if child_id.is_empty() {
                "wrapped definition".to_string()
            } else {
                format!("child module '{child_id}'")
            };
            return Err(KernelPreparationError::from(
                diagnostics::Diagnostics::from(
                    Diagnostic::new(
                        diagnostics::error_codes::KERNEL_POLY_RUNTIME_UNSUPPORTED,
                        Severity::Error,
                        format!(
                            "poly region '{}' cannot render {} of type '{}'",
                            region.node_id().as_str(),
                            child_label,
                            module_type
                        ),
                    )
                    .with_module_id(module_id)
                    .with_suggested_fix(
                        "use a child module supported by the prepared poly runtime",
                    ),
                ),
            ));
        }

        let state_count = child_patch.nodes().len();
        let audio_buffer_count = child_patch.total_output_buffer_count()
            + child_patch
                .nodes()
                .iter()
                .flat_map(|node| node.input_port_spans.iter())
                .map(|span| span.channel_count)
                .sum::<usize>();
        let event_queue_count = child_patch
            .nodes()
            .iter()
            .flat_map(|node| {
                node.input_port_types
                    .iter()
                    .chain(node.output_port_types.iter())
            })
            .filter(|signal_type| **signal_type == SignalType::Event)
            .count()
            .max(1);
        let voices = (0..region.max_voices())
            .map(|voice| {
                CompiledPolyVoiceStorage::new(
                    voice * state_count..(voice + 1) * state_count,
                    voice * audio_buffer_count..(voice + 1) * audio_buffer_count,
                    voice * event_queue_count..(voice + 1) * event_queue_count,
                )
            })
            .collect();
        let boundary = parent
            .nodes()
            .iter()
            .find(|node| node.id.as_str() == region.node_id().as_str())
            .expect("compiled parent retains its poly boundary node");
        let output_accumulators = boundary
            .output_port_names
            .iter()
            .zip(boundary.output_port_types.iter())
            .zip(boundary.output_port_spans.iter())
            .filter(|&((_, signal_type), _)| *signal_type != SignalType::Event)
            .map(|((name, signal_type), span)| {
                CompiledPolyOutputAccumulator::new(name, *signal_type, *span)
            })
            .collect();
        compiled_regions.push(CompiledPolyRegion::new(
            region,
            child_flattened,
            child_patch,
            voices,
            event_queue_capacity,
            output_accumulators,
        ));
    }
    Ok(compiled_regions)
}

fn validate_host_buses(
    flattened: &FlattenedGraph,
    host_buses: &HostBuses,
) -> Result<(), KernelPreparationError> {
    let mut diagnostics = diagnostics::Diagnostics::new();
    for port in flattened.root_ports() {
        let host_channels = match port.direction() {
            PortDirection::Input => host_buses.inputs.get(port.name()),
            PortDirection::Output => host_buses.outputs.get(port.name()),
        };
        if port.direction() == PortDirection::Output && host_channels.is_none() {
            diagnostics.push(
                Diagnostic::new(
                    diagnostics::error_codes::KERNEL_HOST_BUS_MISSING_OUTPUT,
                    Severity::Error,
                    format!(
                        "root output '{}' has no matching host output bus",
                        port.name()
                    ),
                )
                .with_port_name(port.name())
                .with_suggested_fix(
                    "declare a same-named host output bus with the root port's channel count",
                ),
            );
        } else if let Some(host_channels) = host_channels
            && *host_channels != port.channels() as usize
        {
            diagnostics.push(
                Diagnostic::new(
                    diagnostics::error_codes::KERNEL_HOST_BUS_CHANNEL_MISMATCH,
                    Severity::Error,
                    format!(
                        "root port '{}' has {} channels but its host bus has {host_channels}",
                        port.name(),
                        port.channels()
                    ),
                )
                .with_port_name(port.name())
                .with_expected(format!("{} channels", port.channels()))
                .with_actual(format!("{host_channels} channels")),
            );
        }
    }
    if diagnostics.has_errors() {
        Err(KernelPreparationError::from(diagnostics))
    } else {
        Ok(())
    }
}

struct LoweredKernelGraph {
    graph: Graph,
    node_data: BTreeMap<String, CompiledNodeData>,
    root_outputs: BTreeMap<String, crate::kernel::PortRef>,
}

fn lower_kernel_graph(
    flattened: &FlattenedGraph,
    latency_plan: &LatencyPlan,
    resources: &BTreeMap<String, CompiledResourceHandles>,
    sample_assets: &PreparedSampleAssets,
    host_sample_rate_hz: SampleRate,
) -> Result<LoweredKernelGraph, KernelPreparationError> {
    use crate::graph::builtin_ports;

    let mut ids = flattened
        .nodes()
        .iter()
        .map(|node| node.id().as_str().to_string())
        .collect::<BTreeSet<_>>();
    let mut modules = Vec::new();
    let mut node_data = BTreeMap::new();
    for node in flattened.nodes() {
        let mut lowered = ModuleNode::new(ModuleId::new(node.id().as_str()), node.definition());
        for port in node.ports() {
            lowered = match port.direction() {
                PortDirection::Input => {
                    if port.multiplicity() == super::kernel::Multiplicity::Summing {
                        lowered.with_mixing_input(port.name(), port.signal_type())
                    } else {
                        lowered.with_input(port.name(), port.signal_type())
                    }
                }
                PortDirection::Output => lowered.with_output(port.name(), port.signal_type()),
            };
        }
        let kind = ModuleKind::from_str(node.definition()).ok_or_else(|| {
            KernelPreparationError::from(diagnostics::Diagnostics::from(
                CompileError::UnknownModuleType {
                    module_type: node.definition().to_string(),
                }
                .to_diagnostic(),
            ))
        })?;
        let mut data = CompiledNodeData::from_kernel(
            node.id().as_str(),
            kind,
            node.static_args(),
            node.port_defaults(),
        )
        .map_err(|error| {
            KernelPreparationError::from(diagnostics::Diagnostics::from(error.to_diagnostic()))
        })?;
        data.resources = resources
            .get(node.id().as_str())
            .cloned()
            .unwrap_or_default();
        if kind == ModuleKind::SamplePlayer {
            let source_id = match node.static_args().get("source") {
                Some(StaticValue::String(value)) => value.as_str(),
                _ => "",
            };
            let region_id = match node.static_args().get("region") {
                Some(StaticValue::String(value)) => value.as_str(),
                _ => "",
            };
            let source = sample_assets
                .sources()
                .iter()
                .find(|source| source.id() == source_id)
                .ok_or_else(|| {
                    sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_INVALID_REGION,
                        format!(
                            "sample_player '{}' references unknown source '{source_id}'",
                            node.id().as_str()
                        ),
                    )
                })?;
            let region = source
                .declaration()
                .regions
                .iter()
                .find(|region| region.id == region_id)
                .ok_or_else(|| {
                    sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_INVALID_REGION,
                        format!(
                            "sample_player '{}' references unknown region '{region_id}'",
                            node.id().as_str()
                        ),
                    )
                })?;
            let mode = match node.static_args().get("mode") {
                Some(StaticValue::Enum(value)) => value.as_str(),
                _ => "one_shot",
            };
            if mode != "one_shot" && mode != "gated" && mode != "looped" {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_UNSUPPORTED_MODE,
                    format!(
                        "sample_player '{}' does not yet support mode '{mode}'",
                        node.id().as_str()
                    ),
                ));
            }
            if mode == "looped" && region.loop_settings.is_none() {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_LOOP,
                    format!(
                        "sample_player '{}' requires loop points for looped mode",
                        node.id().as_str()
                    ),
                ));
            }
            data.resources.sample = Some(SampleResourceHandle::from_shared(
                source.resource.shared_sample(),
            ));
            let interpolation = match node.static_args().get("interpolation") {
                Some(StaticValue::Enum(value)) if value == "nearest" => {
                    SampleInterpolation::Nearest
                }
                Some(StaticValue::Enum(value)) if value == "cubic" => SampleInterpolation::Cubic,
                _ => SampleInterpolation::Linear,
            };
            data.construction = CompiledConstruction::SamplePlayer {
                region: region.clone(),
                mode: mode.to_string(),
                interpolation,
                playback_rate_scale: f64::from(source.sample().sample_rate_hz())
                    / host_sample_rate_hz.hz(),
            };
        }
        if kind == ModuleKind::SampleSlicer {
            let source_id = match node.static_args().get("source") {
                Some(StaticValue::String(value)) => value.as_str(),
                _ => "",
            };
            let table_id = match node.static_args().get("slice_table") {
                Some(StaticValue::String(value)) => value.as_str(),
                _ => "",
            };
            let source = sample_assets
                .sources()
                .iter()
                .find(|source| source.id() == source_id)
                .ok_or_else(|| {
                    sample_preparation_error(
                        diagnostics::error_codes::KERNEL_SAMPLE_INVALID_SLICE,
                        format!(
                            "sample_slicer '{}' references unknown source '{source_id}'",
                            node.id().as_str()
                        ),
                    )
                })?;
            if table_id != source_id || source.declaration().slices.is_empty() {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_SLICE,
                    format!(
                        "sample_slicer '{}' requires the nonempty slice table of source '{source_id}'",
                        node.id().as_str()
                    ),
                ));
            }
            data.resources.sample = Some(SampleResourceHandle::from_shared(
                source.resource.shared_sample(),
            ));
            data.construction = CompiledConstruction::SampleSlicer {
                slices: source.declaration().slices.clone().into_boxed_slice(),
                playback_rate_scale: f64::from(source.sample().sample_rate_hz())
                    / host_sample_rate_hz.hz(),
            };
        }
        if kind == ModuleKind::SampleMapPlayer {
            let map_id = match node.static_args().get("sample_map") {
                Some(StaticValue::String(value)) => value.as_str(),
                _ => "",
            };
            let map = sample_assets.map_by_id(map_id).ok_or_else(|| {
                sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_INVALID_ZONE,
                    format!(
                        "sample_map_player '{}' references unknown map '{map_id}'",
                        node.id().as_str()
                    ),
                )
            })?;
            if map.selection_mode().is_some_and(|mode| {
                mode != "first_match" && mode != "round_robin" && mode != "random_weighted"
            }) {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_UNSUPPORTED_MODE,
                    format!(
                        "sample_map_player '{}' does not yet support map selection mode",
                        node.id().as_str()
                    ),
                ));
            }
            let max_voices = match node.static_args().get("max_voices") {
                Some(StaticValue::Int(value)) => *value,
                _ => 16,
            };
            if max_voices != 1 {
                return Err(sample_preparation_error(
                    diagnostics::error_codes::KERNEL_SAMPLE_UNSUPPORTED_MODE,
                    format!(
                        "sample_map_player '{}' does not yet support multiple voices",
                        node.id().as_str()
                    ),
                ));
            }
            let mut groups = BTreeMap::new();
            let mut choke_groups = BTreeMap::new();
            let zones = map
                .zones()
                .iter()
                .map(|zone| {
                    let source = &sample_assets.sources()[zone.source_index()];
                    let region = zone.effective_region();
                    let round_robin_group =
                        zone.declaration().round_robin_group.as_ref().map(|name| {
                            if let Some(index) = groups.get(name) {
                                *index
                            } else {
                                let index = groups.len();
                                groups.insert(name.clone(), index);
                                index
                            }
                        });
                    let choke_group = zone.declaration().choke_group.as_ref().map(|name| {
                        if let Some(index) = choke_groups.get(name) {
                            *index
                        } else {
                            let index = choke_groups.len();
                            choke_groups.insert(name.clone(), index);
                            index
                        }
                    });
                    CompiledSampleZone {
                        sample: SampleResourceHandle::from_shared(source.resource.shared_sample()),
                        region: region.clone(),
                        key_range: zone.declaration().key_range,
                        velocity_range: zone.declaration().velocity_range,
                        round_robin_group,
                        choke_group,
                        control_group: zone
                            .declaration()
                            .control_group
                            .map(|group| (group - 1) as usize),
                        weight: zone.declaration().weight.unwrap_or(1),
                        gain: 10.0_f64.powf(
                            (region.gain_db.unwrap_or(0.0)
                                + zone.declaration().gain_db.unwrap_or(0.0))
                                / 20.0,
                        ) as f32,
                        pan: (region.pan.unwrap_or(0.0) + zone.declaration().pan.unwrap_or(0.0))
                            .clamp(-1.0, 1.0) as f32,
                        pitch_ratio: 2.0_f64
                            .powf(zone.declaration().pitch_semitones.unwrap_or(0.0) / 12.0)
                            as f32,
                        playback_rate_scale: f64::from(source.sample().sample_rate_hz())
                            / host_sample_rate_hz.hz(),
                        fade_in_frames: (region.fade_in_ms.unwrap_or(0.0)
                            * f64::from(source.sample().sample_rate_hz())
                            / 1000.0)
                            .round() as usize,
                        fade_out_frames: (region.fade_out_ms.unwrap_or(0.0)
                            * f64::from(source.sample().sample_rate_hz())
                            / 1000.0)
                            .round() as usize,
                    }
                })
                .collect::<Vec<_>>()
                .into_boxed_slice();
            let selection_mode = match map.selection_mode() {
                Some("round_robin") => SampleSelectionMode::RoundRobin,
                Some("random_weighted") => SampleSelectionMode::RandomWeighted,
                _ => SampleSelectionMode::FirstMatch,
            };
            data.construction = CompiledConstruction::SampleMapPlayer {
                zones,
                key_candidates: Arc::clone(&map.key_candidates),
                selection_mode,
                group_count: groups.len(),
                selection_seed: map.selection_seed(),
                reject_new_while_active: matches!(
                    node.static_args().get("voice_steal"),
                    Some(StaticValue::Enum(value)) if value == "reject_new"
                ),
            };
        }
        data.port_channels.extend(
            node.ports()
                .iter()
                .map(|port| (port.name().to_string(), port.channels() as usize)),
        );
        for port in node.ports().iter().filter(|port| {
            port.direction() == PortDirection::Input && port.signal_type() == SignalType::Control
        }) {
            data.control_defaults
                .entry(port.name().to_string())
                .or_insert(0.0);
        }
        node_data.insert(node.id().as_str().to_string(), data);
        modules.push(lowered);
    }

    let mut cables = Vec::new();
    for connection in flattened.connections() {
        if let Some((index, compensation)) = latency_plan
            .compensations()
            .iter()
            .enumerate()
            .find(|(_, compensation)| compensation.connection() == connection)
        {
            let id = format!("{KERNEL_COMPENSATION_EDGE_PREFIX}{index}");
            reserve_generated_id(&mut ids, &id)?;
            modules.push(compensation_delay_node(&id));
            let mut data = CompiledNodeData::compensation_delay(compensation.samples());
            data.port_channels.insert(
                builtin_ports::AUDIO_IN.to_string(),
                compensation.channels() as usize,
            );
            data.port_channels.insert(
                builtin_ports::AUDIO_OUT.to_string(),
                compensation.channels() as usize,
            );
            node_data.insert(id.clone(), data);
            cables.push(Cable::new(
                legacy_ref(connection.source()),
                PortRef::new(ModuleId::new(&id), builtin_ports::AUDIO_IN),
            ));
            cables.push(Cable::new(
                PortRef::new(ModuleId::new(&id), builtin_ports::AUDIO_OUT),
                legacy_ref(connection.destination()),
            ));
        } else {
            cables.push(Cable::new(
                legacy_ref(connection.source()),
                legacy_ref(connection.destination()),
            ));
        }
    }

    let mut root_outputs = BTreeMap::new();
    for (root_name, sources) in flattened.root_output_sources() {
        let Some(source) = sources.first() else {
            continue;
        };
        let source = if let Some((index, compensation)) = latency_plan
            .root_compensations()
            .iter()
            .enumerate()
            .find(|(_, compensation)| {
                compensation.root_port() == root_name && compensation.source() == source
            }) {
            let id = format!("{KERNEL_COMPENSATION_ROOT_PREFIX}{root_name}::{index}");
            reserve_generated_id(&mut ids, &id)?;
            modules.push(compensation_delay_node(&id));
            let mut data = CompiledNodeData::compensation_delay(compensation.samples());
            data.port_channels.insert(
                builtin_ports::AUDIO_IN.to_string(),
                compensation.channels() as usize,
            );
            data.port_channels.insert(
                builtin_ports::AUDIO_OUT.to_string(),
                compensation.channels() as usize,
            );
            node_data.insert(id.clone(), data);
            cables.push(Cable::new(
                legacy_ref(source),
                PortRef::new(ModuleId::new(&id), builtin_ports::AUDIO_IN),
            ));
            PortRef::new(ModuleId::new(id), builtin_ports::AUDIO_OUT)
        } else {
            legacy_ref(source)
        };
        root_outputs.insert(root_name.clone(), kernel_ref_from_legacy(&source));
    }

    Ok(LoweredKernelGraph {
        graph: Graph::new(modules, cables),
        node_data,
        root_outputs,
    })
}

fn kernel_ref_from_legacy(reference: &PortRef) -> crate::kernel::PortRef {
    crate::kernel::PortRef::new(
        crate::kernel::NodeId::new(reference.module_id().as_str()),
        reference.port_name(),
    )
}

fn root_bus_plan(
    flattened: &FlattenedGraph,
    host_buses: &HostBuses,
    root_input_spans: &BTreeMap<String, CompiledPortSpan>,
    root_outputs: &BTreeMap<String, crate::kernel::PortRef>,
    compiled: &CompiledPatch,
) -> RootBusPlan {
    let ports = flattened.root_ports();
    let inputs = ports
        .iter()
        .filter(|port| port.direction() == PortDirection::Input)
        .map(|port| {
            CompiledRootPort::new(
                port.name(),
                port.channels() as usize,
                root_input_spans.get(port.name()).copied(),
                host_buses.inputs.contains_key(port.name()),
            )
        })
        .collect();
    let outputs = ports
        .iter()
        .filter(|port| port.direction() == PortDirection::Output)
        .map(|port| {
            let span = root_outputs.get(port.name()).and_then(|source| {
                compiled
                    .nodes()
                    .iter()
                    .find(|node| node.id.as_str() == source.node().as_str())
                    .and_then(|node| {
                        node.output_port_names
                            .iter()
                            .position(|name| name == source.port())
                            .map(|index| node.output_port_spans[index])
                    })
            });
            CompiledRootPort::new(port.name(), port.channels() as usize, span, true)
        })
        .collect();
    RootBusPlan::new(inputs, outputs)
}

fn compensation_delay_node(id: &str) -> ModuleNode {
    ModuleNode::new(
        ModuleId::new(id),
        crate::builtins::module_types::COMPENSATION_DELAY,
    )
    .with_input(crate::graph::builtin_ports::AUDIO_IN, SignalType::Audio)
    .with_output(crate::graph::builtin_ports::AUDIO_OUT, SignalType::Audio)
}

fn reserve_generated_id(
    ids: &mut BTreeSet<String>,
    id: &str,
) -> Result<(), KernelPreparationError> {
    if ids.insert(id.to_string()) {
        return Ok(());
    }
    Err(KernelPreparationError::from(diagnostics::Diagnostics::from(
        Diagnostic::new(
            diagnostics::error_codes::KERNEL_PREPARATION_GENERATED_ID_COLLISION,
            Severity::Error,
            format!("compiler-generated node id '{id}' collides with an existing node"),
        )
        .with_module_id(id)
        .with_suggested_fix("rename the authored node so compiler-generated compensation nodes remain unambiguous"),
    )))
}

fn legacy_ref(reference: &crate::kernel::PortRef) -> PortRef {
    PortRef::new(ModuleId::new(reference.node().as_str()), reference.port())
}

#[cfg(test)]
pub(crate) fn prepare_instrument_document(
    patch_doc: PatchDocument,
    base_dir: impl AsRef<Path>,
) -> Result<PreparedInstrument, PreparationError> {
    validate_patch_document(&patch_doc)?;
    let resolved_parameters = resolve_patch_parameters(&patch_doc)?;
    let graph = build_validated_graph_with_resolved_parameters(&patch_doc, &resolved_parameters)?;
    let sampler_assets = prepare_assets(&patch_doc, base_dir)?;
    let mut compiled_patch = compile_patch(&graph, &patch_doc)?;
    compiled_patch.attach_legacy_resources(&sampler_assets);

    Ok(PreparedInstrument::new(
        patch_doc,
        resolved_parameters,
        graph,
        compiled_patch,
        sampler_assets,
        PreparationDiagnostics::default(),
    ))
}

#[allow(dead_code)]
#[cfg(test)]
pub(crate) fn prepare_instrument_document_with_preset(
    patch_doc: PatchDocument,
    preset_doc: &PresetDocument,
    base_dir: impl AsRef<Path>,
) -> Result<PreparedInstrument, PreparationError> {
    let patched_doc =
        patch::apply_preset(&patch_doc, preset_doc).map_err(PreparationError::Schema)?;
    prepare_instrument_document(patched_doc, base_dir)
}

#[cfg(test)]
pub(crate) fn load_patch_document(
    path: impl AsRef<Path>,
) -> Result<PatchDocument, PreparationError> {
    patch::load_patch_file(path).map_err(PreparationError::Load)
}

#[cfg(test)]
pub(crate) fn validate_patch_document(patch_doc: &PatchDocument) -> Result<(), PreparationError> {
    patch::validate_patch_schema(patch_doc).map_err(PreparationError::Schema)
}

#[cfg(test)]
pub(crate) fn resolve_patch_parameters(
    patch_doc: &PatchDocument,
) -> Result<BTreeMap<String, BTreeMap<String, ParameterValue>>, PreparationError> {
    patch::resolve_module_parameters(patch_doc).map_err(PreparationError::Schema)
}

#[allow(dead_code)]
#[cfg(test)]
pub(crate) fn build_validated_graph(patch_doc: &PatchDocument) -> Result<Graph, PreparationError> {
    let resolved_parameters = resolve_patch_parameters(patch_doc)?;
    build_validated_graph_with_resolved_parameters(patch_doc, &resolved_parameters)
}

#[cfg(test)]
fn build_validated_graph_with_resolved_parameters(
    patch_doc: &PatchDocument,
    resolved_parameters: &BTreeMap<String, BTreeMap<String, ParameterValue>>,
) -> Result<Graph, PreparationError> {
    let resolved_patch = patch_document_with_resolved_parameters(patch_doc, resolved_parameters);
    let graph = Graph::from_patch_declarations(&resolved_patch);
    graph.validate().map_err(PreparationError::Graph)?;
    Ok(graph)
}

#[cfg(test)]
fn patch_document_with_resolved_parameters(
    patch_doc: &PatchDocument,
    resolved_parameters: &BTreeMap<String, BTreeMap<String, ParameterValue>>,
) -> PatchDocument {
    let mut resolved_patch = patch_doc.clone();

    for module in &mut resolved_patch.modules {
        if let Some(parameters) = resolved_parameters.get(&module.id) {
            module.parameters = parameters.clone();
        }
    }

    resolved_patch.parameters.clear();
    resolved_patch
}

#[cfg(test)]
pub(crate) fn prepare_assets(
    patch_doc: &PatchDocument,
    base_dir: impl AsRef<Path>,
) -> Result<PreparedSamplerAssets, PreparationError> {
    sample::prepare_sampler_assets(patch_doc, base_dir).map_err(PreparationError::Assets)
}

#[cfg(test)]
pub(crate) fn compile_patch(
    graph: &Graph,
    patch_doc: &PatchDocument,
) -> Result<CompiledPatch, PreparationError> {
    compiled_patch::compile(graph, &patch_doc.render).map_err(PreparationError::Compile)
}

#[cfg(test)]
impl PreparationError {
    #[allow(dead_code)]
    pub fn to_diagnostics(&self) -> diagnostics::Diagnostics {
        match self {
            Self::Load(error) => error.to_diagnostic().into(),
            Self::Schema(error) => error.to_diagnostics(),
            Self::Graph(error) => error.to_diagnostics(),
            Self::Assets(error) => Diagnostic::new(
                diagnostics::error_codes::LOADING,
                Severity::Error,
                error.to_string(),
            )
            .into(),
            Self::Compile(error) => error.to_diagnostic().into(),
        }
    }
}

#[cfg(test)]
impl fmt::Display for PreparationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Load(error) => write!(formatter, "patch load failed: {error}"),
            Self::Schema(error) => write!(formatter, "patch schema validation failed: {error}"),
            Self::Graph(error) => write!(formatter, "graph validation failed: {error}"),
            Self::Assets(error) => write!(formatter, "asset preparation failed: {error}"),
            Self::Compile(error) => write!(formatter, "patch compilation failed: {error}"),
        }
    }
}

#[cfg(test)]
impl std::error::Error for PreparationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Load(error) => Some(error),
            Self::Schema(error) => Some(error),
            Self::Graph(error) => Some(error),
            Self::Assets(error) => Some(error),
            Self::Compile(error) => Some(error),
        }
    }
}

#[cfg(test)]
mod tests;
