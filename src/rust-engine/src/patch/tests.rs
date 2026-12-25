use super::*;
use crate::builtins::{
    EVENT_FILTER_NOTE_PARAMETER, EVENT_FILTER_NOTE_SELECTOR, EVENT_FILTER_SELECTOR_PARAMETER,
};

fn schema_error(yaml: &str, case: &str) -> PatchValidationError {
    let patch =
        load_patch_str(yaml).unwrap_or_else(|e| panic!("{case}: patch should parse: {e}"));
    validate_patch_schema(&patch)
        .expect_err(&format!("{case}: patch should fail schema validation"))
}

fn assert_has_code(error: &PatchValidationError, code: &str, case: &str) {
    assert!(
        error.diagnostics().iter().any(|d| d.error_code() == code),
        "{case}: expected diagnostic {code}, got {:?}",
        error
            .diagnostics()
            .iter()
            .map(|d| (d.error_code(), d.message()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn validate_patch_schema_reports_structural_rule_violations() {
    use error_codes::{VALIDATION_INVALID_VALUE, VALIDATION_MISSING_FIELD};

    let cases: &[(&str, &str, &str)] = &[
        (
            "empty metadata.name",
            r#"
metadata:
  name: ""
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: osc
    type: oscillator
"#,
            VALIDATION_MISSING_FIELD,
        ),
        (
            "zero sample rate",
            r#"
metadata:
  name: Zero Rate
render:
  sample_rate_hz: 0
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: osc
    type: oscillator
"#,
            VALIDATION_INVALID_VALUE,
        ),
        (
            "zero block size",
            r#"
metadata:
  name: Zero Block
render:
  sample_rate_hz: 48000
  block_size_frames: 0
  duration_frames: 64
modules:
  - id: osc
    type: oscillator
"#,
            VALIDATION_INVALID_VALUE,
        ),
        (
            "no modules declared",
            r#"
metadata:
  name: Empty
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules: []
"#,
            VALIDATION_MISSING_FIELD,
        ),
        (
            "duplicate module id",
            r#"
metadata:
  name: Dupes
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: osc
    type: oscillator
  - id: osc
    type: oscillator
"#,
            VALIDATION_INVALID_VALUE,
        ),
        (
            "empty module type",
            r#"
metadata:
  name: No Type
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: osc
    type: ""
"#,
            VALIDATION_MISSING_FIELD,
        ),
    ];

    for (case, yaml, expected_code) in cases {
        let error = schema_error(yaml, case);
        assert_has_code(&error, expected_code, case);
    }
}

#[test]
fn patch_load_error_formats_and_maps_to_loading_diagnostic() {
    let variants = [
        PatchLoadError::UnsupportedFormat {
            path: PathBuf::from("song.txt"),
        },
        PatchLoadError::ReadFailed {
            path: PathBuf::from("song.yaml"),
            message: "denied".to_string(),
        },
        PatchLoadError::ParseFailed {
            path: Some(PathBuf::from("song.yaml")),
            message: "bad yaml".to_string(),
        },
        PatchLoadError::ParseFailed {
            path: None,
            message: "bad yaml".to_string(),
        },
    ];

    for variant in &variants {
        assert!(
            !variant.to_string().is_empty(),
            "every load error should render a message"
        );
        assert_eq!(
            variant.to_diagnostic().error_code(),
            error_codes::LOADING,
            "load errors map to the loading diagnostic code"
        );
    }

    assert!(
        PatchLoadError::UnsupportedFormat {
            path: PathBuf::from("song.txt"),
        }
        .to_string()
        .contains("unsupported patch format"),
        "unsupported format message should name the problem"
    );
}

#[test]
fn preset_load_error_renders_each_variant() {
    let variants = [
        PresetLoadError::UnsupportedFormat {
            path: PathBuf::from("preset.txt"),
        },
        PresetLoadError::ReadFailed {
            path: PathBuf::from("preset.yaml"),
            message: "denied".to_string(),
        },
        PresetLoadError::ParseFailed {
            path: Some(PathBuf::from("preset.yaml")),
            message: "bad".to_string(),
        },
        PresetLoadError::ParseFailed {
            path: None,
            message: "bad".to_string(),
        },
    ];

    for variant in &variants {
        assert!(
            variant.to_string().contains("preset"),
            "preset load errors should mention the preset"
        );
    }
}

#[test]
fn port_reference_deserialize_rejects_malformed_references() {
    let malformed = ["nodot", "mod.", ".port", "a.b.c"];
    for reference in malformed {
        let yaml = format!("\"{reference}\"");
        let parsed: Result<PortReference, _> = serde_yaml::from_str(&yaml);
        assert!(
            parsed.is_err(),
            "malformed reference {reference} should be rejected"
        );
    }

    let parsed: PortReference =
        serde_yaml::from_str("\"osc.out\"").expect("valid module_id.port_name should parse");
    assert_eq!(
        parsed.to_string(),
        "osc.out",
        "round-trips to its text form"
    );
}

#[test]
fn event_filter_yaml_preserves_readable_note_selector_configuration() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Event Filter
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: kick_filter
    type: event_filter
    parameters:
      selector: note
      note: 36
"#,
    )
    .expect("event_filter patch should parse");

    validate_patch_schema(&patch).expect("event_filter selector should validate");

    assert_eq!(patch.modules[0].module_type, module_types::EVENT_FILTER);
    assert_eq!(
        patch.modules[0]
            .parameters
            .get(EVENT_FILTER_SELECTOR_PARAMETER),
        Some(&ParameterValue::Text(
            EVENT_FILTER_NOTE_SELECTOR.to_string()
        ))
    );
    assert_eq!(
        patch.modules[0].parameters.get(EVENT_FILTER_NOTE_PARAMETER),
        Some(&ParameterValue::Number(36.0))
    );
}

#[test]
fn event_filter_yaml_rejects_hidden_signal_chain_fields() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Hidden Chain
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: bad_filter
    type: event_filter
    parameters:
      selector: note
      note: 36
    modules: []
"#,
    )
    .expect("patch should parse");

    let error = validate_patch_schema(&patch).expect_err("hidden chain should fail");

    assert!(
        error
            .to_string()
            .contains("hidden signal-chain field modules")
    );
    assert!(error.to_string().contains("external patch modules"));
}

#[test]
fn event_filter_yaml_rejects_sequencing_fields() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Hidden Sequencer
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: bad_filter
    type: event_filter
    parameters:
      selector: note
      note: 36
    pattern: x---
"#,
    )
    .expect("patch should parse");

    let error = validate_patch_schema(&patch).expect_err("hidden sequencing should fail");

    assert!(error.to_string().contains("sequencing field pattern"));
    assert!(error.to_string().contains("explicit external modules"));
}

#[test]
fn script_module_rejects_audio_rate_output_ports_before_graph_preparation() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Script Audio Output
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    outputs:
      - name: audio
        signal_type: audio
"#,
    )
    .expect("patch should parse");

    let diagnostics = validate_patch_schema(&patch)
        .expect_err("audio-rate script output should fail")
        .to_diagnostics();

    assert!(diagnostics.all().iter().any(|diagnostic| {
        diagnostic.error_code() == error_codes::SCRIPT_UNSUPPORTED_PORT
            && diagnostic.module_id() == Some("mapper")
            && diagnostic.port_name() == Some("audio")
    }));
}

#[test]
fn script_module_rejects_audio_rate_input_ports_before_graph_preparation() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Script Audio Input
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: rhai
      source: |
        fn process(ctx) {}
    inputs:
      - name: audio
        signal_type: audio
"#,
    )
    .expect("patch should parse");

    let diagnostics = validate_patch_schema(&patch)
        .expect_err("audio-rate script input should fail")
        .to_diagnostics();

    assert!(diagnostics.all().iter().any(|diagnostic| {
        diagnostic.error_code() == error_codes::SCRIPT_UNSUPPORTED_PORT
            && diagnostic.module_id() == Some("mapper")
            && diagnostic.port_name() == Some("audio")
    }));
}

#[test]
fn script_module_rejects_filesystem_network_blocking_random_and_allocation_tokens() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Script Unsupported API
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: rhai
      source: |
        fn process(ctx) {
          let data = std::fs::read_file("secret");
          network::send(data);
          thread::sleep(1);
          random();
          alloc(128);
        }
    inputs:
      - name: notes
        signal_type: event
    outputs:
      - name: velocity
        signal_type: control
"#,
    )
    .expect("patch should parse");

    let diagnostics = validate_patch_schema(&patch)
        .expect_err("unsupported script APIs should fail")
        .to_diagnostics();

    for token in ["std::fs", "network", "thread::", "random", "alloc"] {
        assert!(diagnostics.all().iter().any(|diagnostic| {
            diagnostic.error_code() == error_codes::SCRIPT_UNSUPPORTED_API
                && diagnostic.module_id() == Some("mapper")
                && diagnostic.actual() == Some(token)
        }));
    }
}

#[test]
fn script_module_accepts_event_and_control_ports_with_deterministic_source() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Script Control Mapper
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: rhai
      source: |
        fn process(ctx) {}
    inputs:
      - name: notes
        signal_type: event
    outputs:
      - name: velocity
        signal_type: control
      - name: routed_notes
        signal_type: event
"#,
    )
    .expect("patch should parse");

    validate_patch_schema(&patch).expect("event/control script should validate");
}

#[test]
fn script_module_accepts_rhai_language_and_inline_source_parameters() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Parameter Script
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: rhai
      source: |
        fn process(ctx) {}
    inputs:
      - name: notes
        signal_type: event
    outputs:
      - name: accent
        signal_type: control
"#,
    )
    .expect("patch should parse");

    validate_patch_schema(&patch).expect("rhai parameter script should validate");

    assert_eq!(
        patch.modules[0].parameters.get(SCRIPT_LANGUAGE_PARAMETER),
        Some(&ParameterValue::Text(SCRIPT_LANGUAGE_RHAI.to_string()))
    );
    assert!(matches!(
        patch.modules[0].parameters.get(SCRIPT_SOURCE_PARAMETER),
        Some(ParameterValue::Text(source)) if source.contains("fn process(ctx)")
    ));
}

#[test]
fn script_module_rejects_missing_source_for_rhai_language() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Missing Source
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: rhai
"#,
    )
    .expect("patch should parse");

    let diagnostics = validate_patch_schema(&patch)
        .expect_err("missing source should fail")
        .to_diagnostics();

    assert!(diagnostics.all().iter().any(|diagnostic| {
        diagnostic.error_code() == error_codes::VALIDATION_MISSING_FIELD
            && diagnostic.module_id() == Some("mapper")
    }));
}

#[test]
fn script_module_rejects_unsupported_language() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Unsupported Language
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: lua
      source: |
        function process(ctx) end
"#,
    )
    .expect("patch should parse");

    let diagnostics = validate_patch_schema(&patch)
        .expect_err("unsupported language should fail")
        .to_diagnostics();

    assert!(diagnostics.all().iter().any(|diagnostic| {
        diagnostic.error_code() == error_codes::SCRIPT_VALIDATION
            && diagnostic.expected() == Some(SCRIPT_LANGUAGE_RHAI)
            && diagnostic.actual() == Some("lua")
    }));
}

#[test]
fn script_module_rejects_malformed_rhai_source() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Malformed Rhai
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: rhai
      source: |
        fn process(ctx) {
"#,
    )
    .expect("patch should parse");

    let diagnostics = validate_patch_schema(&patch)
        .expect_err("malformed Rhai should fail")
        .to_diagnostics();

    assert!(diagnostics.all().iter().any(|diagnostic| {
        diagnostic.error_code() == error_codes::SCRIPT_PARSE
            && diagnostic.module_id() == Some("mapper")
    }));
}

#[test]
fn script_module_rejects_missing_process_entry_point() {
    let patch = load_patch_str(
        r#"
metadata:
  name: Missing Process
render:
  sample_rate_hz: 48000
  block_size_frames: 64
  duration_frames: 64
modules:
  - id: mapper
    type: script
    parameters:
      language: rhai
      source: |
        fn route(ctx) {}
"#,
    )
    .expect("patch should parse");

    let diagnostics = validate_patch_schema(&patch)
        .expect_err("missing process should fail")
        .to_diagnostics();

    assert!(diagnostics.all().iter().any(|diagnostic| {
        diagnostic.error_code() == error_codes::SCRIPT_VALIDATION
            && diagnostic.expected() == Some("fn process(ctx)")
    }));
}
