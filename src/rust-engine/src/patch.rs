use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::builtins::{
    BuiltInModuleDefinition, BuiltInModuleRegistry, ParameterMetadata, ParameterValueType,
    SCRIPT_LANGUAGE_PARAMETER, SCRIPT_LANGUAGE_RHAI, SCRIPT_SOURCE_PARAMETER, module_types,
};
#[cfg(test)]
use crate::diagnostics::{self, Diagnostic, Diagnostics, Severity, error_codes};
#[cfg(test)]
use crate::script::{RhaiScriptRuntime, ScriptPrepareError, ScriptRuntimeLimits};

#[path = "patch_module.rs"]
#[cfg(test)]
mod patch_module;

#[cfg(test)]
pub use patch_module::{
    ModuleBindingDeclaration, ModuleDefinitionDeclaration, ModuleInputDeclaration,
    ModuleOutputDeclaration,
};

#[cfg(test)]
mod schema_validation;

#[cfg(test)]
pub use schema_validation::validate_patch_schema;
#[cfg(test)]
use schema_validation::{
    parameter_value_type_name, preset_target_type_name, preset_value_matches_type,
};

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[cfg(test)]
pub struct PatchDocument {
    pub metadata: PatchMetadata,
    #[serde(default)]
    pub instrument: Option<InstrumentIdentity>,
    #[serde(default)]
    pub preset_surface: PresetSurfaceDeclaration,
    pub render: RenderSettings,
    #[serde(default)]
    pub assets: Vec<AssetDeclaration>,
    #[serde(default)]
    pub module_definitions: Vec<ModuleDefinitionDeclaration>,
    pub modules: Vec<ModuleDeclaration>,
    #[serde(default)]
    pub connections: Vec<ConnectionDeclaration>,
    #[serde(default)]
    pub voice_allocation: VoiceAllocation,
    /// Top-level parameter overrides keyed by module_id.
    #[serde(default)]
    pub parameters: BTreeMap<String, BTreeMap<String, ParameterValue>>,
    /// Named preset parameter sets. Each preset maps module_id -> { param_name: value }.
    #[serde(default)]
    pub presets: BTreeMap<String, BTreeMap<String, BTreeMap<String, ParameterValue>>>,
    /// Optional active preset name. Declared presets are inert unless selected here.
    #[serde(default)]
    pub selected_preset: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct InstrumentIdentity {
    pub id: String,
    pub preset_schema_version: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[cfg(test)]
pub struct PresetSurfaceDeclaration {
    #[serde(default)]
    pub parameters: Vec<PresetParameterTargetDeclaration>,
    #[serde(default)]
    pub assets: Vec<PresetAssetTargetDeclaration>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct PresetDocument {
    pub name: String,
    pub instrument: InstrumentIdentity,
    #[serde(default)]
    pub values: BTreeMap<String, ParameterValue>,
    #[serde(default)]
    pub assets: BTreeMap<String, String>,
    #[serde(default)]
    pub metadata: Option<PresetMetadata>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_yaml::Value>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PresetMetadata {
    pub author: Option<String>,
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[cfg(test)]
pub struct PresetParameterTargetDeclaration {
    pub name: String,
    #[serde(rename = "type")]
    pub value_type: PresetTargetType,
    pub default: ParameterValue,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    pub maps_to: PortReference,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[cfg(test)]
pub struct PresetAssetTargetDeclaration {
    pub name: String,
    pub kind: AssetKind,
    pub default: String,
    pub maps_to: PortReference,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg(test)]
pub enum PresetTargetType {
    Boolean,
    Number,
    Integer,
    Text,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[cfg(test)]
pub struct PatchMetadata {
    pub name: String,
    pub version: Option<String>,
    pub author: Option<String>,
}

pub const DEFAULT_DURATION_FRAMES: u64 = 48_000;

fn default_duration_frames() -> u64 {
    DEFAULT_DURATION_FRAMES
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RenderSettings {
    pub sample_rate_hz: u32,
    pub block_size_frames: u32,
    #[serde(default = "default_duration_frames")]
    pub duration_frames: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[cfg(test)]
pub struct AssetDeclaration {
    pub id: String,
    pub kind: AssetKind,
    pub path: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg(test)]
pub enum AssetKind {
    Sample,
    Script,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[cfg(test)]
pub struct ModuleDeclaration {
    pub id: String,
    #[serde(rename = "type")]
    pub module_type: String,
    #[serde(default)]
    pub inputs: Vec<PortDeclaration>,
    #[serde(default)]
    pub outputs: Vec<PortDeclaration>,
    #[serde(default)]
    pub parameters: BTreeMap<String, ParameterValue>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_yaml::Value>,
}

#[cfg(test)]
const EVENT_ROUTING_SIGNAL_CHAIN_FIELDS: &[&str] = &[
    "module_definitions",
    "modules",
    "connections",
    "assets",
    "audio_outputs",
    "mix_outputs",
];
#[cfg(test)]
const EVENT_ROUTING_SEQUENCING_FIELDS: &[&str] = &[
    "pattern",
    "patterns",
    "steps",
    "tempo",
    "transport",
    "clock",
];
#[cfg(test)]
const SCRIPT_SOURCE_FIELD: &str = "source";
#[cfg(test)]
const SCRIPT_DISALLOWED_API_TOKENS: &[&str] = &[
    "std::fs",
    "fs::",
    "read_file",
    "write_file",
    "network",
    "socket",
    "sleep",
    "thread::",
    "random",
    "alloc",
];
#[cfg(test)]
const PRESET_STRUCTURAL_FIELDS: &[&str] = &[
    "module_definitions",
    "modules",
    "connections",
    "render",
    "events",
    "event_sequence",
    "scripts",
    "scheduling",
    "schedule",
    "feedback",
];

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[cfg(test)]
pub struct PortDeclaration {
    pub name: String,
    pub signal_type: SignalType,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg(test)]
pub enum SignalType {
    Audio,
    Control,
    Event,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum ParameterValue {
    Boolean(bool),
    Number(f64),
    Text(String),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[cfg(test)]
pub struct ConnectionDeclaration {
    pub from: PortReference,
    pub to: PortReference,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct PortReference {
    pub module_id: String,
    pub port_name: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[cfg(test)]
pub struct VoiceAllocation {
    pub max_voices: u32,
    #[serde(default)]
    pub stealing: VoiceStealingPolicy,
}

#[cfg(test)]
impl Default for VoiceAllocation {
    fn default() -> Self {
        Self {
            max_voices: 1,
            stealing: VoiceStealingPolicy::Disabled,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg(test)]
pub enum VoiceStealingPolicy {
    #[default]
    Disabled,
    OldestActive,
}

#[derive(Debug)]
#[cfg(test)]
pub enum PatchLoadError {
    UnsupportedFormat {
        path: PathBuf,
    },
    ReadFailed {
        path: PathBuf,
        message: String,
    },
    ParseFailed {
        path: Option<PathBuf>,
        message: String,
    },
}

#[derive(Debug)]
pub enum PresetLoadError {
    UnsupportedFormat {
        path: PathBuf,
    },
    ReadFailed {
        path: PathBuf,
        message: String,
    },
    ParseFailed {
        path: Option<PathBuf>,
        message: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg(test)]
pub struct PatchValidationError {
    diagnostics: Diagnostics,
}

#[cfg(test)]
impl PatchValidationError {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    pub fn extend(&mut self, diagnostics: impl IntoIterator<Item = Diagnostic>) {
        self.diagnostics.extend(diagnostics);
    }

    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }

    pub fn len(&self) -> usize {
        self.diagnostics.len()
    }
}

#[cfg(test)]
pub fn load_patch_file(path: impl AsRef<Path>) -> Result<PatchDocument, PatchLoadError> {
    let path = path.as_ref();

    if !is_yaml_path(path) {
        return Err(PatchLoadError::UnsupportedFormat {
            path: path.to_path_buf(),
        });
    }

    let yaml = fs::read_to_string(path).map_err(|error| PatchLoadError::ReadFailed {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;

    load_patch_str(&yaml).map_err(|error| match error {
        PatchLoadError::ParseFailed { message, .. } => PatchLoadError::ParseFailed {
            path: Some(path.to_path_buf()),
            message,
        },
        error => error,
    })
}

#[cfg(test)]
pub fn load_patch_str(yaml: &str) -> Result<PatchDocument, PatchLoadError> {
    serde_yaml::from_str(yaml).map_err(|error| PatchLoadError::ParseFailed {
        path: None,
        message: error.to_string(),
    })
}

pub fn load_preset_file(path: impl AsRef<Path>) -> Result<PresetDocument, PresetLoadError> {
    let path = path.as_ref();

    if !is_yaml_path(path) {
        return Err(PresetLoadError::UnsupportedFormat {
            path: path.to_path_buf(),
        });
    }

    let yaml = fs::read_to_string(path).map_err(|error| PresetLoadError::ReadFailed {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;

    load_preset_str(&yaml).map_err(|error| match error {
        PresetLoadError::ParseFailed { message, .. } => PresetLoadError::ParseFailed {
            path: Some(path.to_path_buf()),
            message,
        },
        error => error,
    })
}

pub fn load_preset_str(yaml: &str) -> Result<PresetDocument, PresetLoadError> {
    serde_yaml::from_str(yaml).map_err(|error| PresetLoadError::ParseFailed {
        path: None,
        message: error.to_string(),
    })
}

#[cfg(test)]
pub fn validate_preset_compatibility(
    patch: &PatchDocument,
    preset: &PresetDocument,
) -> Result<(), PatchValidationError> {
    let mut result = PatchValidationError::new();

    let Some(instrument) = patch.instrument.as_ref() else {
        result.push(Diagnostic::new(
            error_codes::VALIDATION_MISSING_FIELD,
            Severity::Error,
            "patch does not declare instrument preset identity",
        ));
        return Err(result);
    };

    if instrument.id != preset.instrument.id {
        result.push(
            Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!(
                    "preset targets instrument {}, but patch instrument is {}",
                    preset.instrument.id, instrument.id
                ),
            )
            .with_expected(&instrument.id)
            .with_actual(&preset.instrument.id),
        );
    }

    if instrument.preset_schema_version != preset.instrument.preset_schema_version {
        result.push(
            Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!(
                    "preset schema version {} does not match patch preset schema version {}",
                    preset.instrument.preset_schema_version, instrument.preset_schema_version
                ),
            )
            .with_expected(instrument.preset_schema_version.to_string())
            .with_actual(preset.instrument.preset_schema_version.to_string()),
        );
    }

    if result.is_empty() {
        Ok(())
    } else {
        Err(result)
    }
}

#[cfg(test)]
pub fn validate_preset(
    patch: &PatchDocument,
    preset: &PresetDocument,
) -> Result<(), PatchValidationError> {
    let mut result = PatchValidationError::new();

    if let Err(error) = validate_preset_compatibility(patch, preset) {
        result.extend(error.diagnostics().iter().cloned());
    }

    validate_preset_structural_fields(preset, &mut result);
    validate_preset_values(patch, preset, &mut result);
    validate_preset_asset_values(patch, preset, &mut result);

    if result.is_empty() {
        Ok(())
    } else {
        Err(result)
    }
}

#[cfg(test)]
pub fn apply_preset(
    patch: &PatchDocument,
    preset: &PresetDocument,
) -> Result<PatchDocument, PatchValidationError> {
    validate_preset(patch, preset)?;

    let mut patched = patch.clone();

    for target in &patch.preset_surface.parameters {
        apply_preset_parameter_value(&mut patched, &target.maps_to, target.default.clone());
    }
    for (name, value) in &preset.values {
        let target = patch
            .preset_surface
            .parameters
            .iter()
            .find(|target| target.name == *name)
            .expect("preset validation should reject unknown parameter targets");
        apply_preset_parameter_value(&mut patched, &target.maps_to, value.clone());
    }

    for target in &patch.preset_surface.assets {
        apply_preset_parameter_value(
            &mut patched,
            &target.maps_to,
            ParameterValue::Text(target.default.clone()),
        );
    }
    for (name, asset_id) in &preset.assets {
        let target = patch
            .preset_surface
            .assets
            .iter()
            .find(|target| target.name == *name)
            .expect("preset validation should reject unknown asset targets");
        apply_preset_parameter_value(
            &mut patched,
            &target.maps_to,
            ParameterValue::Text(asset_id.clone()),
        );
    }

    Ok(patched)
}

#[cfg(test)]
fn apply_preset_parameter_value(
    patch: &mut PatchDocument,
    destination: &PortReference,
    value: ParameterValue,
) {
    let Some(module) = patch
        .modules
        .iter_mut()
        .find(|module| module.id == destination.module_id)
    else {
        return;
    };

    module
        .parameters
        .insert(destination.port_name.clone(), value);
}

#[cfg(test)]
fn validate_preset_structural_fields(
    preset: &PresetDocument,
    diagnostics: &mut PatchValidationError,
) {
    for field in preset.extra_fields.keys() {
        if PRESET_STRUCTURAL_FIELDS.contains(&field.as_str()) {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!(
                    "preset document cannot declare structural field {field}; graph structure belongs in the patch"
                ),
            ));
        }
    }
}

#[cfg(test)]
fn validate_preset_values(
    patch: &PatchDocument,
    preset: &PresetDocument,
    diagnostics: &mut PatchValidationError,
) {
    for (name, value) in &preset.values {
        let Some(target) = patch
            .preset_surface
            .parameters
            .iter()
            .find(|target| target.name == *name)
        else {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!("unknown preset target {name}"),
            ));
            continue;
        };

        if !preset_value_matches_type(value, target.value_type) {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_TYPE_MISMATCH,
                    Severity::Error,
                    format!(
                        "preset target {name} has incompatible value type: expected {}, got {}",
                        preset_target_type_name(target.value_type),
                        parameter_value_type_name(value)
                    ),
                )
                .with_expected(preset_target_type_name(target.value_type))
                .with_actual(parameter_value_type_name(value)),
            );
            continue;
        }

        if let (ParameterValue::Number(actual), Some(min)) = (value, target.min)
            && *actual < min
        {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!("preset target {name} is below minimum {min}: {actual}"),
            ));
        }
        if let (ParameterValue::Number(actual), Some(max)) = (value, target.max)
            && *actual > max
        {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!("preset target {name} is above maximum {max}: {actual}"),
            ));
        }
    }
}

#[cfg(test)]
fn validate_preset_asset_values(
    patch: &PatchDocument,
    preset: &PresetDocument,
    diagnostics: &mut PatchValidationError,
) {
    for (name, asset_id) in &preset.assets {
        let Some(target) = patch
            .preset_surface
            .assets
            .iter()
            .find(|target| target.name == *name)
        else {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!("unknown preset target {name}"),
            ));
            continue;
        };

        let Some(asset) = patch.assets.iter().find(|asset| asset.id == *asset_id) else {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!("preset target {name} references missing asset {asset_id}"),
            ));
            continue;
        };

        if asset.kind != target.kind {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_TYPE_MISMATCH,
                    Severity::Error,
                    format!(
                        "preset target {name} expected {:?} asset, got {:?}",
                        target.kind, asset.kind
                    ),
                )
                .with_expected(format!("{:?}", target.kind).to_lowercase())
                .with_actual(format!("{:?}", asset.kind).to_lowercase()),
            );
        }
    }
}

#[cfg(test)]
pub fn resolve_module_parameters(
    patch: &PatchDocument,
) -> Result<BTreeMap<String, BTreeMap<String, ParameterValue>>, PatchValidationError> {
    validate_patch_schema(patch)?;

    let registry = BuiltInModuleRegistry::new();
    let selected_preset = patch
        .selected_preset
        .as_deref()
        .and_then(|name| patch.presets.get(name));
    let mut resolved = BTreeMap::new();

    for module in &patch.modules {
        let mut values = BTreeMap::new();

        if let Some(definition) = registry.get(&module.module_type) {
            for parameter in definition.parameters() {
                if let Some(default) = default_parameter_value(parameter) {
                    values.insert(parameter.name().to_string(), default);
                }
            }
        }

        for (name, value) in &module.parameters {
            values.insert(name.clone(), value.clone());
        }

        if let Some(preset_modules) = selected_preset
            && let Some(overrides) = preset_modules.get(&module.id)
        {
            for (name, value) in overrides {
                values.insert(name.clone(), value.clone());
            }
        }

        if let Some(overrides) = patch.parameters.get(&module.id) {
            for (name, value) in overrides {
                values.insert(name.clone(), value.clone());
            }
        }

        resolved.insert(module.id.clone(), values);
    }

    Ok(resolved)
}

#[cfg(test)]
fn default_parameter_value(metadata: &ParameterMetadata) -> Option<ParameterValue> {
    let default = metadata.default()?;

    match metadata.value_type() {
        ParameterValueType::Integer | ParameterValueType::Number => {
            default.parse::<f64>().ok().map(ParameterValue::Number)
        }
        ParameterValueType::Text => Some(ParameterValue::Text(default.to_string())),
    }
}

#[cfg(test)]
impl<'de> Deserialize<'de> for PortReference {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        let (module_id, port_name) = value.split_once('.').ok_or_else(|| {
            serde::de::Error::custom("port reference must use module_id.port_name")
        })?;

        if module_id.is_empty() || port_name.is_empty() || port_name.contains('.') {
            return Err(serde::de::Error::custom(
                "port reference must use module_id.port_name",
            ));
        }

        Ok(Self {
            module_id: module_id.to_string(),
            port_name: port_name.to_string(),
        })
    }
}

#[cfg(test)]
impl fmt::Display for PatchLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat { path } => {
                write!(formatter, "unsupported patch format: {}", path.display())
            }
            Self::ReadFailed { path, message } => {
                write!(
                    formatter,
                    "failed to read patch {}: {message}",
                    path.display()
                )
            }
            Self::ParseFailed { path, message } => match path {
                Some(path) => write!(
                    formatter,
                    "failed to parse patch {}: {message}",
                    path.display()
                ),
                None => write!(formatter, "failed to parse patch: {message}"),
            },
        }
    }
}

impl fmt::Display for PresetLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat { path } => {
                write!(formatter, "unsupported preset format: {}", path.display())
            }
            Self::ReadFailed { path, message } => {
                write!(
                    formatter,
                    "failed to read preset {}: {message}",
                    path.display()
                )
            }
            Self::ParseFailed { path, message } => {
                if let Some(path) = path {
                    write!(
                        formatter,
                        "failed to parse preset {}: {message}",
                        path.display()
                    )
                } else {
                    write!(formatter, "failed to parse preset: {message}")
                }
            }
        }
    }
}

impl std::error::Error for PresetLoadError {}

#[cfg(test)]
impl std::error::Error for PatchLoadError {}

#[cfg(test)]
impl PatchLoadError {
    pub fn to_diagnostic(&self) -> Diagnostic {
        match self {
            Self::UnsupportedFormat { path } => Diagnostic::new(
                error_codes::LOADING,
                Severity::Error,
                format!("unsupported patch format: {}", path.display()),
            ),
            Self::ReadFailed { path, message } => Diagnostic::new(
                error_codes::LOADING,
                Severity::Error,
                format!("failed to read patch {}: {message}", path.display()),
            ),
            Self::ParseFailed { path, message } => {
                let mut d = Diagnostic::new(
                    error_codes::LOADING,
                    Severity::Error,
                    format!("failed to parse patch: {message}"),
                );
                if let Some(path) = path {
                    d = d.with_source_location(diagnostics::SourceLocation::new(
                        Some(path.to_string_lossy().to_string()),
                        None,
                        None,
                    ));
                }
                d
            }
        }
    }
}

#[cfg(test)]
impl PatchValidationError {
    pub fn to_diagnostics(&self) -> Diagnostics {
        self.diagnostics.clone()
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        self.diagnostics.all()
    }
}

#[cfg(test)]
impl fmt::Display for PortReference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.module_id, self.port_name)
    }
}

#[cfg(test)]
impl fmt::Display for PatchValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "patch validation failed")?;

        for diagnostic in self.diagnostics.all() {
            write!(formatter, "\n- {diagnostic}")?;
        }

        Ok(())
    }
}

#[cfg(test)]
impl std::error::Error for PatchValidationError {}

fn is_yaml_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| matches!(extension, "yaml" | "yml"))
}

#[cfg(test)]
pub(super) fn validate_port_reference(
    label: &str,
    reference: &PortReference,
    diagnostics: &mut PatchValidationError,
) {
    if reference.module_id.trim().is_empty() || reference.port_name.trim().is_empty() {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!("{label} must use a non-empty module_id.port_name reference"),
        ));
    }
}

#[cfg(test)]
mod tests;
