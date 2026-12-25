//! Lowering of a flattened kernel graph to the executable module graph and its root bus plan.

use super::{
    HostBuses, KERNEL_COMPENSATION_EDGE_PREFIX, KERNEL_COMPENSATION_ROOT_PREFIX,
    KernelPreparationError, PreparedSampleAssets, sample_preparation_error,
};
use crate::builtins::module_kind::ModuleKind;
use crate::compiled_patch::{
    CompileError, CompiledConstruction, CompiledNodeData, CompiledPatch, CompiledPortSpan,
    ControlRange,
    CompiledResourceHandles, CompiledRootPort, CompiledSampleZone, RootBusPlan,
    SampleInterpolation, SampleResourceHandle, SampleSelectionMode,
};
use crate::diagnostics;
use crate::diagnostics::{Diagnostic, Severity};
use crate::graph::{Cable, Graph, ModuleId, ModuleNode, PortDirection, PortRef, SignalType};
use crate::kernel::POLY_DEFINITION;
use crate::kernel::builtins::UNCLAMPED_RANGED_INPUTS;
use crate::kernel::flatten::AtomicNode;
use crate::kernel::StaticValue;
use crate::kernel::flatten::FlattenedGraph;
use crate::kernel::latency::LatencyPlan;
use crate::render_settings::SampleRate;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) struct LoweredKernelGraph {
    pub(super) graph: Graph,
    pub(super) node_data: BTreeMap<String, CompiledNodeData>,
    pub(super) root_outputs: BTreeMap<String, crate::kernel::PortRef>,
}

/// The declared range of each control input of `node` that the render path
/// enforces. A `poly` boundary only forwards its inputs, so the voice modules
/// behind it enforce their own.
fn enforced_control_ranges(node: &AtomicNode) -> BTreeMap<String, ControlRange> {
    if node.definition() == POLY_DEFINITION {
        return BTreeMap::new();
    }
    node.ports()
        .iter()
        .filter(|port| {
            port.direction() == PortDirection::Input
                && port.signal_type() == SignalType::Control
                && !UNCLAMPED_RANGED_INPUTS.contains(&(node.definition(), port.name()))
        })
        .filter_map(|port| {
            let default = port.control_default()?;
            (default.min().is_some() || default.max().is_some()).then(|| {
                let range = ControlRange {
                    min: default.min().map_or(f32::NEG_INFINITY, |min| min as f32),
                    max: default.max().map_or(f32::INFINITY, |max| max as f32),
                };
                (port.name().to_string(), range)
            })
        })
        .collect()
}

pub(super) fn lower_kernel_graph(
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
                    if port.multiplicity() == crate::kernel::Multiplicity::Summing {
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
        data.control_ranges = enforced_control_ranges(node);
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

pub(super) fn root_bus_plan(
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
