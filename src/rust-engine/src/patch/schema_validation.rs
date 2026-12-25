//! Structural and preset-surface validation of legacy patch documents.

use super::{
    AssetKind, BTreeMap, BTreeSet, BuiltInModuleDefinition, BuiltInModuleRegistry, Diagnostic,
    EVENT_ROUTING_SEQUENCING_FIELDS, EVENT_ROUTING_SIGNAL_CHAIN_FIELDS, ModuleDeclaration,
    ParameterMetadata, ParameterValue, ParameterValueType, PatchDocument, PatchValidationError,
    PresetAssetTargetDeclaration, PresetParameterTargetDeclaration, PresetTargetType,
    RhaiScriptRuntime, SCRIPT_DISALLOWED_API_TOKENS, SCRIPT_LANGUAGE_PARAMETER,
    SCRIPT_LANGUAGE_RHAI, SCRIPT_SOURCE_FIELD, SCRIPT_SOURCE_PARAMETER, ScriptPrepareError,
    ScriptRuntimeLimits, Severity, SignalType, error_codes, module_types, patch_module,
    validate_port_reference,
};

#[cfg(test)]
pub fn validate_patch_schema(patch: &PatchDocument) -> Result<(), PatchValidationError> {
    let mut result = PatchValidationError::new();
    let registry = BuiltInModuleRegistry::new();

    if patch.metadata.name.trim().is_empty() {
        result.push(Diagnostic::new(
            error_codes::VALIDATION_MISSING_FIELD,
            Severity::Error,
            "metadata.name is required",
        ));
    }

    if patch.render.sample_rate_hz == 0 {
        result.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            "render.sample_rate_hz must be greater than zero",
        ));
    }

    if patch.render.block_size_frames == 0 {
        result.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            "render.block_size_frames must be greater than zero",
        ));
    }

    if patch.modules.is_empty() {
        result.push(Diagnostic::new(
            error_codes::VALIDATION_MISSING_FIELD,
            Severity::Error,
            "modules must declare at least one module",
        ));
    }

    patch_module::validate_module_definitions(patch, &mut result);

    let mut module_ids = BTreeSet::new();
    for module in &patch.modules {
        if module.id.trim().is_empty() {
            result.push(
                Diagnostic::new(
                    error_codes::VALIDATION_MISSING_FIELD,
                    Severity::Error,
                    "module.id is required",
                )
                .with_module_id(&module.id),
            );
        } else if !module_ids.insert(module.id.as_str()) {
            result.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!("duplicate module id: {}", module.id),
                )
                .with_module_id(&module.id),
            );
        }

        if module.module_type.trim().is_empty() {
            result.push(
                Diagnostic::new(
                    error_codes::VALIDATION_MISSING_FIELD,
                    Severity::Error,
                    format!("module {} type is required", module.id),
                )
                .with_module_id(&module.id),
            );
        }

        for port in module.inputs.iter().chain(module.outputs.iter()) {
            if port.name.trim().is_empty() {
                result.push(
                    Diagnostic::new(
                        error_codes::VALIDATION_MISSING_FIELD,
                        Severity::Error,
                        format!("module {} port name is required", module.id),
                    )
                    .with_module_id(&module.id),
                );
            }
        }

        if module.module_type == module_types::SAMPLER {
            validate_sampler_asset_reference(module, patch, &mut result);
        }

        if module.module_type == module_types::EVENT_FILTER {
            validate_event_routing_module(module, &mut result);
        }

        if module.module_type == module_types::SCRIPT {
            validate_script_module(module, &mut result);
        }

        validate_declared_parameters_for_module(
            "module parameter",
            &module.id,
            &module.module_type,
            &module.parameters,
            &registry,
            &mut result,
        );

        patch_module::validate_module_instance_bindings(module, patch, &mut result);
    }

    if patch.voice_allocation.max_voices == 0 {
        result.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            "voice_allocation.max_voices must be greater than zero",
        ));
    }

    validate_selected_preset(patch, &mut result);
    validate_asset_usage(patch, &mut result);
    validate_patch_level_parameters(patch, &registry, &mut result);
    validate_presets(patch, &registry, &mut result);
    validate_preset_surface(patch, &registry, &mut result);

    for connection in &patch.connections {
        validate_port_reference("connection.from", &connection.from, &mut result);
        validate_port_reference("connection.to", &connection.to, &mut result);
    }

    if result.is_empty() {
        Ok(())
    } else {
        Err(result)
    }
}

#[cfg(test)]
fn validate_script_module(module: &ModuleDeclaration, diagnostics: &mut PatchValidationError) {
    for input in &module.inputs {
        if input.signal_type == SignalType::Audio {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::SCRIPT_UNSUPPORTED_PORT,
                    Severity::Error,
                    format!(
                        "script module {} input {} cannot be audio-rate in the initial implementation",
                        module.id, input.name
                    ),
                )
                .with_module_id(&module.id)
                .with_port_name(&input.name)
                .with_expected("event or control input")
                .with_actual("audio input")
                .with_suggested_fix("move audio-rate DSP into a Rust primitive or YAML module"),
            );
        }
    }

    for output in &module.outputs {
        if output.signal_type == SignalType::Audio {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::SCRIPT_UNSUPPORTED_PORT,
                    Severity::Error,
                    format!(
                        "script module {} output {} cannot be audio-rate in the initial implementation",
                        module.id, output.name
                    ),
                )
                .with_module_id(&module.id)
                .with_port_name(&output.name)
                .with_expected("event or control output")
                .with_actual("audio output")
                .with_suggested_fix("move audio-rate DSP into a Rust primitive or YAML module"),
            );
        }
    }

    if let Some(language) = module.parameters.get(SCRIPT_LANGUAGE_PARAMETER) {
        match language {
            ParameterValue::Text(value) if value == SCRIPT_LANGUAGE_RHAI => {}
            ParameterValue::Text(value) => {
                diagnostics.push(
                    Diagnostic::new(
                        error_codes::SCRIPT_VALIDATION,
                        Severity::Error,
                        format!(
                            "script module {} language {value} is not supported",
                            module.id
                        ),
                    )
                    .with_module_id(&module.id)
                    .with_expected(SCRIPT_LANGUAGE_RHAI)
                    .with_actual(value)
                    .with_suggested_fix("use language: rhai"),
                );
                return;
            }
            other => {
                diagnostics.push(
                    Diagnostic::new(
                        error_codes::VALIDATION_TYPE_MISMATCH,
                        Severity::Error,
                        format!("script module {} language must be a string", module.id),
                    )
                    .with_module_id(&module.id)
                    .with_expected("string")
                    .with_actual(format!("{other:?}")),
                );
                return;
            }
        }
    }

    let source = match script_source(module) {
        Some(Ok(source)) => source,
        Some(Err(diagnostic)) => {
            diagnostics.push(diagnostic);
            return;
        }
        None => {
            if module.parameters.contains_key(SCRIPT_LANGUAGE_PARAMETER) {
                diagnostics.push(
                    Diagnostic::new(
                        error_codes::VALIDATION_MISSING_FIELD,
                        Severity::Error,
                        format!("script module {} source is required", module.id),
                    )
                    .with_module_id(&module.id)
                    .with_expected("inline source string"),
                );
            }
            return;
        }
    };

    match RhaiScriptRuntime::compile(source, ScriptRuntimeLimits::default()) {
        Ok(_) => {}
        Err(ScriptPrepareError::Parse { message }) => diagnostics.push(
            Diagnostic::new(
                error_codes::SCRIPT_PARSE,
                Severity::Error,
                format!("script module {} Rhai source failed to parse", module.id),
            )
            .with_module_id(&module.id)
            .with_expected("valid Rhai source")
            .with_actual(message),
        ),
        Err(ScriptPrepareError::MissingEntryPoint) => diagnostics.push(
            Diagnostic::new(
                error_codes::SCRIPT_VALIDATION,
                Severity::Error,
                format!("script module {} must define process(ctx)", module.id),
            )
            .with_module_id(&module.id)
            .with_expected("fn process(ctx)"),
        ),
    }

    for token in SCRIPT_DISALLOWED_API_TOKENS {
        if source.contains(token) {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::SCRIPT_UNSUPPORTED_API,
                    Severity::Error,
                    format!(
                        "script module {} uses unsupported API token {token}",
                        module.id
                    ),
                )
                .with_module_id(&module.id)
                .with_expected("deterministic event/control script without filesystem, network, blocking, random, or allocation APIs")
                .with_actual(*token)
                .with_suggested_fix("remove the unsupported API call or implement the behaviour as a Rust primitive"),
            );
        }
    }
}

#[cfg(test)]
fn script_source(module: &ModuleDeclaration) -> Option<Result<&str, Diagnostic>> {
    if let Some(source) = module.parameters.get(SCRIPT_SOURCE_PARAMETER) {
        return Some(match source {
            ParameterValue::Text(value) => Ok(value.as_str()),
            other => Err(Diagnostic::new(
                error_codes::VALIDATION_TYPE_MISMATCH,
                Severity::Error,
                format!("script module {} source must be a string", module.id),
            )
            .with_module_id(&module.id)
            .with_expected("string")
            .with_actual(format!("{other:?}"))),
        });
    }

    let source = module.extra_fields.get(SCRIPT_SOURCE_FIELD)?;
    Some(match source.as_str() {
        Some(source) => Ok(source),
        None => Err(Diagnostic::new(
            error_codes::VALIDATION_TYPE_MISMATCH,
            Severity::Error,
            format!("script module {} source must be a string", module.id),
        )
        .with_module_id(&module.id)
        .with_expected("string")
        .with_actual(format!("{:?}", source))),
    })
}

#[cfg(test)]
fn validate_event_routing_module(
    module: &ModuleDeclaration,
    diagnostics: &mut PatchValidationError,
) {
    for field in module.extra_fields.keys() {
        if EVENT_ROUTING_SIGNAL_CHAIN_FIELDS.contains(&field.as_str()) {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!(
                        "event-routing module {} cannot declare hidden signal-chain field {field}; model signal chains as external patch modules",
                        module.id
                    ),
                )
                .with_module_id(&module.id)
                .with_suggested_fix("move signal-chain behavior into explicit external modules"),
            );
        } else if EVENT_ROUTING_SEQUENCING_FIELDS.contains(&field.as_str()) {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!(
                        "event-routing module {} cannot declare sequencing field {field}; model sequencing as explicit external modules",
                        module.id
                    ),
                )
                .with_module_id(&module.id)
                .with_suggested_fix("move sequencing behavior into explicit external modules"),
            );
        } else {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!(
                        "event-routing module {} has unsupported field {field}",
                        module.id
                    ),
                )
                .with_module_id(&module.id),
            );
        }
    }
}

#[cfg(test)]
fn validate_declared_parameters_for_module(
    source_label: &str,
    module_id: &str,
    module_type: &str,
    parameters: &BTreeMap<String, ParameterValue>,
    registry: &BuiltInModuleRegistry,
    diagnostics: &mut PatchValidationError,
) {
    let Some(definition) = registry.get(module_type) else {
        return;
    };

    for (name, value) in parameters {
        let Some(metadata) = definition.parameters().iter().find(|p| p.name() == name) else {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!(
                        "{source_label} {module_id}.{name} is not declared by module type {module_type}"
                    ),
                )
                .with_module_id(module_id)
                .with_expected(declared_parameter_names(definition))
                .with_actual(name)
                .with_suggested_fix(format!(
                    "remove {name} or choose one of the declared parameters for {module_type}"
                )),
            );
            continue;
        };

        validate_parameter_value(source_label, module_id, name, value, metadata, diagnostics);
    }
}

#[cfg(test)]
fn validate_parameter_value(
    source_label: &str,
    module_id: &str,
    name: &str,
    value: &ParameterValue,
    metadata: &ParameterMetadata,
    diagnostics: &mut PatchValidationError,
) {
    if !parameter_value_matches_type(value, metadata.value_type()) {
        diagnostics.push(
            Diagnostic::new(
                error_codes::VALIDATION_TYPE_MISMATCH,
                Severity::Error,
                format!(
                    "{source_label} {module_id}.{name} has wrong type: expected {}, got {}",
                    parameter_type_name(metadata.value_type()),
                    parameter_value_type_name(value),
                ),
            )
            .with_module_id(module_id)
            .with_expected(parameter_type_name(metadata.value_type()))
            .with_actual(parameter_value_type_name(value))
            .with_suggested_fix(format!(
                "set {module_id}.{name} to a {} value",
                parameter_type_name(metadata.value_type())
            )),
        );
        return;
    }

    if let Some(values) = metadata.enum_values()
        && let ParameterValue::Text(actual) = value
        && !values.iter().any(|allowed| allowed == actual)
    {
        diagnostics.push(
            Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!("{source_label} {module_id}.{name} has invalid enum value {actual}"),
            )
            .with_module_id(module_id)
            .with_expected(format!("one of [{}]", values.join(", ")))
            .with_actual(actual)
            .with_suggested_fix(format!(
                "set {module_id}.{name} to one of [{}]",
                values.join(", ")
            )),
        );
    }

    if let (ParameterValue::Number(actual), Some((min, max))) = (value, metadata.range()) {
        if *actual < min {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!("{source_label} {module_id}.{name} is below minimum {min}: {actual}"),
                )
                .with_module_id(module_id)
                .with_expected(format!(">= {min}"))
                .with_actual(actual.to_string())
                .with_suggested_fix(format!("set {module_id}.{name} to at least {min}")),
            );
        } else if *actual > max {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!("{source_label} {module_id}.{name} is above maximum {max}: {actual}"),
                )
                .with_module_id(module_id)
                .with_expected(format!("<= {max}"))
                .with_actual(actual.to_string())
                .with_suggested_fix(format!("set {module_id}.{name} to at most {max}")),
            );
        }
    }
}

#[cfg(test)]
fn parameter_value_matches_type(value: &ParameterValue, expected: ParameterValueType) -> bool {
    match (value, expected) {
        (ParameterValue::Number(value), ParameterValueType::Integer) => value.fract() == 0.0,
        (ParameterValue::Number(_), ParameterValueType::Number) => true,
        (ParameterValue::Text(_), ParameterValueType::Text) => true,
        _ => false,
    }
}

#[cfg(test)]
fn parameter_type_name(value_type: ParameterValueType) -> &'static str {
    match value_type {
        ParameterValueType::Integer => "integer",
        ParameterValueType::Number => "number",
        ParameterValueType::Text => "string",
    }
}

#[cfg(test)]
pub(super) fn parameter_value_type_name(value: &ParameterValue) -> &'static str {
    match value {
        ParameterValue::Boolean(_) => "boolean",
        ParameterValue::Number(_) => "number",
        ParameterValue::Text(_) => "string",
    }
}

#[cfg(test)]
fn declared_parameter_names(definition: &BuiltInModuleDefinition) -> String {
    let names = definition
        .parameters()
        .iter()
        .map(|parameter| parameter.name())
        .collect::<Vec<_>>();

    if names.is_empty() {
        "no declared parameters".to_string()
    } else {
        format!("one of [{}]", names.join(", "))
    }
}

#[cfg(test)]
fn validate_sampler_asset_reference(
    module: &ModuleDeclaration,
    patch: &PatchDocument,
    diagnostics: &mut PatchValidationError,
) {
    let Some(asset_parameter) = module.parameters.get("asset") else {
        diagnostics.push(
            Diagnostic::new(
                error_codes::VALIDATION_MISSING_FIELD,
                Severity::Error,
                format!(
                    "sampler module {} missing required asset parameter",
                    module.id
                ),
            )
            .with_module_id(&module.id),
        );
        return;
    };

    let ParameterValue::Text(asset_id) = asset_parameter else {
        diagnostics.push(
            Diagnostic::new(
                error_codes::VALIDATION_TYPE_MISMATCH,
                Severity::Error,
                format!(
                    "sampler module {} asset parameter must be a text asset ID",
                    module.id
                ),
            )
            .with_module_id(&module.id),
        );
        return;
    };

    let Some(asset) = patch.assets.iter().find(|asset| asset.id == *asset_id) else {
        diagnostics.push(
            Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!(
                    "sampler module {} references missing asset {}",
                    module.id, asset_id
                ),
            )
            .with_module_id(&module.id)
            .with_expected(asset_id),
        );
        return;
    };

    if asset.kind != AssetKind::Sample {
        diagnostics.push(
            Diagnostic::new(
                error_codes::VALIDATION_TYPE_MISMATCH,
                Severity::Error,
                format!(
                    "sampler module {} references asset {} with kind {:?}; expected sample",
                    module.id, asset_id, asset.kind
                ),
            )
            .with_module_id(&module.id)
            .with_expected("sample")
            .with_actual(format!("{:?}", asset.kind)),
        );
    }
}

#[cfg(test)]
fn collect_referenced_asset_ids<'a>(patch: &'a PatchDocument) -> BTreeSet<&'a str> {
    let mut ids: BTreeSet<&'a str> = BTreeSet::new();

    for module in &patch.modules {
        if let Some(ParameterValue::Text(asset_id)) = module.parameters.get("asset") {
            ids.insert(asset_id.as_str());
        }
    }

    for definition in &patch.module_definitions {
        for module in &definition.modules {
            if let Some(ParameterValue::Text(asset_id)) = module.parameters.get("asset") {
                ids.insert(asset_id.as_str());
            }
        }
    }

    ids
}

#[cfg(test)]
fn validate_asset_usage(patch: &PatchDocument, diagnostics: &mut PatchValidationError) {
    let referenced = collect_referenced_asset_ids(patch);

    for asset in &patch.assets {
        if !referenced.contains(asset.id.as_str()) {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Warning,
                format!(
                    "unused asset {} with kind {:?} declared but not referenced by any module",
                    asset.id, asset.kind
                ),
            ));
        }
    }
}

#[cfg(test)]
fn validate_selected_preset(patch: &PatchDocument, diagnostics: &mut PatchValidationError) {
    let Some(name) = patch.selected_preset.as_deref() else {
        return;
    };

    if name.trim().is_empty() {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_MISSING_FIELD,
            Severity::Error,
            "selected_preset must not be empty",
        ));
        return;
    }

    if !patch.presets.contains_key(name) {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!("selected_preset {name} is not declared"),
        ));
    }
}

#[cfg(test)]
fn validate_patch_level_parameters(
    patch: &PatchDocument,
    registry: &BuiltInModuleRegistry,
    diagnostics: &mut PatchValidationError,
) {
    for (module_id, params) in &patch.parameters {
        let Some(module) = patch.modules.iter().find(|m| m.id == *module_id) else {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_INVALID_VALUE,
                    Severity::Error,
                    format!("patch parameters reference unknown module {module_id}"),
                )
                .with_module_id(module_id),
            );
            continue;
        };

        for param_name in params.keys() {
            if module.parameters.contains_key(param_name) {
                diagnostics.push(
                    Diagnostic::new(
                        error_codes::VALIDATION_INVALID_VALUE,
                        Severity::Error,
                        format!(
                            "patch parameter {module_id}.{param_name} conflicts with module-level parameter"
                        ),
                    )
                    .with_module_id(module_id),
                );
            }
        }

        validate_declared_parameters_for_module(
            "patch parameter",
            module_id,
            &module.module_type,
            params,
            registry,
            diagnostics,
        );
    }
}

#[cfg(test)]
fn validate_presets(
    patch: &PatchDocument,
    registry: &BuiltInModuleRegistry,
    diagnostics: &mut PatchValidationError,
) {
    for (preset_name, modules) in &patch.presets {
        if preset_name.trim().is_empty() {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_MISSING_FIELD,
                Severity::Error,
                "preset name must not be empty",
            ));
        }

        for (module_id, params) in modules {
            let Some(module) = patch.modules.iter().find(|m| m.id == *module_id) else {
                diagnostics.push(
                    Diagnostic::new(
                        error_codes::VALIDATION_INVALID_VALUE,
                        Severity::Error,
                        format!("preset {preset_name} references unknown module {module_id}"),
                    )
                    .with_module_id(module_id),
                );
                continue;
            };

            validate_declared_parameters_for_module(
                "preset parameter",
                module_id,
                &module.module_type,
                params,
                registry,
                diagnostics,
            );
        }
    }
}

#[cfg(test)]
fn validate_preset_surface(
    patch: &PatchDocument,
    registry: &BuiltInModuleRegistry,
    diagnostics: &mut PatchValidationError,
) {
    let mut target_names = BTreeSet::new();

    for target in &patch.preset_surface.parameters {
        validate_preset_target_name(&target.name, &mut target_names, diagnostics);

        if !preset_value_matches_type(&target.default, target.value_type) {
            diagnostics.push(
                Diagnostic::new(
                    error_codes::VALIDATION_TYPE_MISMATCH,
                    Severity::Error,
                    format!(
                        "preset target {} default has incompatible type",
                        target.name
                    ),
                )
                .with_expected(preset_target_type_name(target.value_type))
                .with_actual(parameter_value_type_name(&target.default)),
            );
        }

        if let (ParameterValue::Number(default), Some(min)) = (&target.default, target.min)
            && *default < min
        {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!(
                    "preset target {} default {} is below minimum {}",
                    target.name, default, min
                ),
            ));
        }
        if let (ParameterValue::Number(default), Some(max)) = (&target.default, target.max)
            && *default > max
        {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!(
                    "preset target {} default {} is above maximum {}",
                    target.name, default, max
                ),
            ));
        }

        validate_preset_parameter_destination(patch, registry, target, diagnostics);
    }

    for target in &patch.preset_surface.assets {
        validate_preset_target_name(&target.name, &mut target_names, diagnostics);
        validate_preset_asset_destination(patch, registry, target, diagnostics);
    }
}

#[cfg(test)]
fn validate_preset_target_name(
    name: &str,
    target_names: &mut BTreeSet<String>,
    diagnostics: &mut PatchValidationError,
) {
    if name.trim().is_empty() {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_MISSING_FIELD,
            Severity::Error,
            "preset target name is required",
        ));
    } else if !target_names.insert(name.to_string()) {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!("duplicate preset target {name}"),
        ));
    }
}

#[cfg(test)]
fn validate_preset_parameter_destination(
    patch: &PatchDocument,
    registry: &BuiltInModuleRegistry,
    target: &PresetParameterTargetDeclaration,
    diagnostics: &mut PatchValidationError,
) {
    let Some(module) = patch
        .modules
        .iter()
        .find(|module| module.id == target.maps_to.module_id)
    else {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!(
                "preset target {} maps to unresolved destination {}.{}",
                target.name, target.maps_to.module_id, target.maps_to.port_name
            ),
        ));
        return;
    };

    if let Some(definition) = registry.get(&module.module_type) {
        if !definition
            .parameters()
            .iter()
            .any(|parameter| parameter.name() == target.maps_to.port_name)
        {
            diagnostics.push(Diagnostic::new(
                error_codes::VALIDATION_INVALID_VALUE,
                Severity::Error,
                format!(
                    "preset target {} maps to unresolved destination {}.{}",
                    target.name, target.maps_to.module_id, target.maps_to.port_name
                ),
            ));
        }
        return;
    }

    let Some(definition) = patch
        .module_definitions
        .iter()
        .find(|definition| definition.module_type == module.module_type)
    else {
        return;
    };

    if !definition
        .parameters
        .iter()
        .any(|parameter| parameter.name == target.maps_to.port_name)
    {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!(
                "preset target {} maps to unresolved destination {}.{}",
                target.name, target.maps_to.module_id, target.maps_to.port_name
            ),
        ));
    }
}

#[cfg(test)]
fn validate_preset_asset_destination(
    patch: &PatchDocument,
    registry: &BuiltInModuleRegistry,
    target: &PresetAssetTargetDeclaration,
    diagnostics: &mut PatchValidationError,
) {
    let Some(default_asset) = patch.assets.iter().find(|asset| asset.id == target.default) else {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!(
                "preset target {} references missing default asset {}",
                target.name, target.default
            ),
        ));
        return;
    };

    if default_asset.kind != target.kind {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_TYPE_MISMATCH,
            Severity::Error,
            format!(
                "preset target {} default asset {} has kind {:?}; expected {:?}",
                target.name, target.default, default_asset.kind, target.kind
            ),
        ));
    }

    let Some(module) = patch
        .modules
        .iter()
        .find(|module| module.id == target.maps_to.module_id)
    else {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!(
                "preset target {} maps to unresolved destination {}.{}",
                target.name, target.maps_to.module_id, target.maps_to.port_name
            ),
        ));
        return;
    };

    let destination_is_declared = registry
        .get(&module.module_type)
        .map(|definition| {
            definition
                .parameters()
                .iter()
                .any(|parameter| parameter.name() == target.maps_to.port_name)
        })
        .unwrap_or(false);

    if !destination_is_declared {
        diagnostics.push(Diagnostic::new(
            error_codes::VALIDATION_INVALID_VALUE,
            Severity::Error,
            format!(
                "preset target {} maps to unresolved destination {}.{}",
                target.name, target.maps_to.module_id, target.maps_to.port_name
            ),
        ));
    }
}

#[cfg(test)]
pub(super) fn preset_value_matches_type(
    value: &ParameterValue,
    expected: PresetTargetType,
) -> bool {
    match (value, expected) {
        (ParameterValue::Boolean(_), PresetTargetType::Boolean) => true,
        (ParameterValue::Number(value), PresetTargetType::Integer) => value.fract() == 0.0,
        (ParameterValue::Number(_), PresetTargetType::Number) => true,
        (ParameterValue::Text(_), PresetTargetType::Text) => true,
        _ => false,
    }
}

#[cfg(test)]
pub(super) fn preset_target_type_name(value_type: PresetTargetType) -> &'static str {
    match value_type {
        PresetTargetType::Boolean => "boolean",
        PresetTargetType::Integer => "integer",
        PresetTargetType::Number => "number",
        PresetTargetType::Text => "string",
    }
}
