//! Shared capability, bus, and parameter metadata for kernel patches.

use serde::{Deserialize, Serialize};

use super::DefinitionMetadata;
use crate::graph::{PortDirection, SignalType};

/// Base slot assigned monotonically to newly added public parameters beyond
/// the 23 established `dandrum.trigger.advanced-drums.v1` compatibility slots.
pub const DYNAMIC_HOST_SLOT_BASE: u32 = 0x6000;

/// Preserved VST3/host slot assignments for `dandrum.trigger.advanced-drums.v1`.
pub const LEGACY_ADVANCED_DRUMS_SLOTS: [(u32, &str); 23] = [
    (0x1001, "drums.pitch_ratio"),
    (0x1002, "drums.start_offset"),
    (0x1003, "drums.level"),
    (0x1004, "drums.pan"),
    (0x1005, "drums.variation"),
    (0x2001, "drums.kick.pitch_ratio"),
    (0x2002, "drums.kick.start_offset"),
    (0x2003, "drums.kick.level"),
    (0x2004, "drums.kick.pan"),
    (0x3001, "drums.snare.pitch_ratio"),
    (0x3002, "drums.snare.start_offset"),
    (0x3003, "drums.snare.level"),
    (0x3004, "drums.snare.pan"),
    (0x3005, "drums.snare.variation"),
    (0x4001, "drums.closed_hat.pitch_ratio"),
    (0x4002, "drums.closed_hat.start_offset"),
    (0x4003, "drums.closed_hat.level"),
    (0x4004, "drums.closed_hat.pan"),
    (0x5001, "drums.open_hat.pitch_ratio"),
    (0x5002, "drums.open_hat.start_offset"),
    (0x5003, "drums.open_hat.level"),
    (0x5004, "drums.open_hat.pan"),
    (0x5005, "drums.open_hat.variation"),
];

pub fn legacy_host_slot(parameter_id: &str) -> Option<u32> {
    LEGACY_ADVANCED_DRUMS_SLOTS
        .iter()
        .find(|(_, name)| *name == parameter_id)
        .map(|(slot, _)| *slot)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParameterValueType {
    #[default]
    Float,
    Integer,
    Enum,
    Boolean,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParameterDomain {
    #[default]
    Linear,
    Log,
    Bipolar,
    Decibel,
    Pan,
    Pitch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParameterEditScope {
    #[default]
    Instrument,
    Group,
    PolyRegion,
    Layer,
    Module,
}

/// When a change to a control value takes effect. Ordered from the most
/// immediate to the least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParameterUpdateTiming {
    #[default]
    Live,
    NextEvent,
    Preparation,
}

impl ParameterUpdateTiming {
    pub const LIVE_NAME: &'static str = "live";
    pub const NEXT_EVENT_NAME: &'static str = "next_event";
    pub const PREPARATION_NAME: &'static str = "preparation";

    /// The name documents and hosts use.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Live => Self::LIVE_NAME,
            Self::NextEvent => Self::NEXT_EVENT_NAME,
            Self::Preparation => Self::PREPARATION_NAME,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParameterEligibility {
    pub automation: bool,
    pub modulation: bool,
    pub preset: bool,
}

impl Default for ParameterEligibility {
    fn default() -> Self {
        Self {
            automation: true,
            modulation: true,
            preset: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateProvenance {
    pub template_id: String,
    pub template_role: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParameterMetadata {
    pub id: String,
    pub port_name: String,
    pub host_slot: u32,
    pub name: String,
    pub value_type: ParameterValueType,
    pub enum_values: Vec<String>,
    pub unit: String,
    pub domain: ParameterDomain,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub default: f64,
    pub step: Option<f64>,
    pub edit_scope: ParameterEditScope,
    pub eligibility: ParameterEligibility,
    pub update_timing: ParameterUpdateTiming,
    pub provenance: Option<TemplateProvenance>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusMetadata {
    pub id: String,
    pub name: String,
    pub direction: PortDirection,
    pub signal_type: SignalType,
    pub channels: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterCapabilities {
    pub modulation: bool,
    pub fx: bool,
    pub analysis: bool,
    pub multi_poly: bool,
    pub arbitrary_buses: bool,
    pub dynamic_host_parameter_rescan: bool,
}

impl AdapterCapabilities {
    pub fn kernel_default() -> Self {
        Self {
            modulation: true,
            fx: true,
            analysis: false,
            multi_poly: true,
            arbitrary_buses: true,
            dynamic_host_parameter_rescan: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PatchCapabilityManifest {
    pub module_types: Vec<DefinitionMetadata>,
    pub parameters: Vec<ParameterMetadata>,
    pub buses: Vec<BusMetadata>,
    pub features: AdapterCapabilities,
}
