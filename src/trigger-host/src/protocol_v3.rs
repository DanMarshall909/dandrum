//! Clean named-JSON v3 editor protocol running alongside legacy v1/v2 frames.
//!
//! All requests use `{ version: 3, attachmentId, requestId, method, params }`
//! and emit `{ version: 3, instanceId, attachmentId, requestId, status: "ok" | "error", result | error }`
//! with structured `{ code, message, details, revision, generation }` faults.

use crate::{
    editor_bridge::BrowserRequest,
    editor_commands::{NativeSelectionAdmission, command_error, parameter_values},
    parameters::{
        EditorNoteCommand, ParameterController, ParameterError, ParameterReply,
    },
    protocol::{
        AdmittedContext, AdmittedV3Request, EditorCommand, EditorProtocol,
        PATCH_DOCUMENT_BYTES_LIMIT, ProtocolError, V3_PROTOCOL_VERSION, V3Admission,
    },
};
use dandrum_instrument_session::RequestId;
use serde::Deserialize;
use std::{sync::Arc, time::Instant};

#[derive(Deserialize)]
struct VersionHeader {
    version: Option<u32>,
}

/// Inspect only the framing version field to route v3 envelopes cleanly.
pub fn is_v3_frame(message: &str) -> bool {
    serde_json::from_str::<VersionHeader>(message)
        .ok()
        .is_some_and(|header| header.version == Some(V3_PROTOCOL_VERSION))
}

#[derive(Debug)]
struct Fault {
    code: &'static str,
    message: String,
    details: serde_json::Value,
}

impl Fault {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: serde_json::Value::Null,
        }
    }

    fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = details;
        self
    }

    fn from_protocol(error: ProtocolError) -> Self {
        let code = match error {
            ProtocolError::Malformed => "malformed",
            ProtocolError::Oversized => "oversized",
            ProtocolError::UnsupportedVersion => "unsupportedVersion",
            ProtocolError::StaleAttachment => "staleAttachment",
            ProtocolError::InvalidArguments => "invalidArguments",
            ProtocolError::CapabilityUnavailable => "capabilityUnavailable",
            ProtocolError::UnknownSelection => "unknownSelection",
            ProtocolError::Busy => "busy",
            ProtocolError::CommandRejected => "commandRejected",
            ProtocolError::DuplicateRequest => "duplicateRequest",
            ProtocolError::ConflictingRequest => "conflictingRequest",
            ProtocolError::StaleRequest => "staleRequest",
            ProtocolError::RetiredRequest => "retiredRequest",
            ProtocolError::IdentityExhausted => "identityExhausted",
            ProtocolError::Session(_) => "sessionError",
        };
        Self::new(code, format!("{error:?}"))
    }

    fn from_parameter(error: ParameterError) -> Self {
        match error {
            ParameterError::Protocol(inner) => Self::from_protocol(inner),
            ParameterError::Session(ref inner) => match inner {
                dandrum_instrument_session::SessionError::InvalidDocument(_) => {
                    Self::new("invalidPatch", format!("{inner:?}"))
                }
                _ => Self::new(
                    match command_error(ParameterError::Session(inner.clone())) {
                        ProtocolError::StaleRequest => "staleRequest",
                        _ => "commandRejected",
                    },
                    format!("{inner:?}"),
                ),
            },
            ParameterError::StaleGeneration => Self::new("staleGeneration", "Stale document generation"),
            ParameterError::UnknownParameter => Self::new("unknownParameter", "Unknown parameter identifier"),
            ParameterError::QueueFull | ParameterError::SessionWorkerBusy => {
                Self::new("busy", format!("{error:?}"))
            }
            ParameterError::InvalidSurface => {
                Self::new("invalidPatch", "Patch failed validation against host requirements")
            }
            other => Self::new("commandRejected", format!("{other:?}")),
        }
    }
}

/// Dispatch one authenticated `v3` frame and encode its named-JSON reply.
pub fn dispatch_with_publication(
    controller: &mut ParameterController,
    attachment: &str,
    request_id: &str,
    message: &str,
) -> Result<(String, Option<u64>), ParameterError> {
    let mut publication = None;
    let outcome = match controller.admit_v3(message) {
        Ok(V3Admission::New(request)) => {
            dispatch_admitted(controller, &request, &mut publication)
        }
        Ok(V3Admission::Duplicate) => Err(Fault::from_protocol(ProtocolError::DuplicateRequest)),
        Err(error) => Err(Fault::from_parameter(error)),
    };
    encode_reply(controller, attachment, request_id, outcome)
        .map(|frame| (frame, publication))
}

/// Begin a native chooser capability when requested via `v3` (`files.choose`).
pub fn begin_native_selection(
    controller: &mut ParameterController,
    attachment: &str,
    request: &BrowserRequest<'_>,
) -> Result<NativeSelectionAdmission, ParameterError> {
    let outcome = match controller.admit_v3(request.message()) {
        Ok(V3Admission::New(admitted)) => {
            if admitted.method != "files.choose" {
                Err(Fault::new("invalidArguments", "Expected files.choose method"))
            } else {
                controller
                    .v3_context(&admitted)
                    .and_then(|context| controller.begin_selection_value(&context, admitted.request_id))
                    .map_err(Fault::from_parameter)
            }
        }
        Ok(V3Admission::Duplicate) => Err(Fault::from_protocol(ProtocolError::DuplicateRequest)),
        Err(error) => Err(Fault::from_parameter(error)),
    };
    match outcome {
        Ok((permit, value)) => {
            let reply = encode_reply(controller, attachment, request.request_id(), Ok(value))?;
            Ok(NativeSelectionAdmission::Ready { permit, reply })
        }
        Err(fault) => {
            let reply = encode_reply(controller, attachment, request.request_id(), Err(fault))?;
            Ok(NativeSelectionAdmission::Rejected { reply })
        }
    }
}

pub fn encode_protocol_error(
    controller: &ParameterController,
    attachment_id: &str,
    request_id: &str,
    error: ProtocolError,
) -> Result<String, ParameterError> {
    encode_reply(
        controller,
        attachment_id,
        request_id,
        Err(Fault::from_protocol(error)),
    )
}

fn encode_reply(
    controller: &ParameterController,
    attachment: &str,
    request_id: &str,
    outcome: Result<serde_json::Value, Fault>,
) -> Result<String, ParameterError> {
    let wire_result = outcome.map_err(|fault| {
        controller.v3_error_payload(fault.code, fault.message, fault.details)
    });
    controller.encode_v3_reply(attachment, request_id, wire_result)
}

fn dispatch_admitted(
    controller: &mut ParameterController,
    request: &AdmittedV3Request,
    publication: &mut Option<u64>,
) -> Result<serde_json::Value, Fault> {
    let context = controller
        .v3_context(request)
        .map_err(Fault::from_parameter)?;
    let params = &request.params;
    match request.method.as_str() {
        "session.get" => controller
            .sampler_projection_value(&context.snapshot, &context.attachment_id.to_string())
            .map_err(Fault::from_parameter),
        "session.applyPatch" => handle_apply_patch(controller, &context, params),
        "session.undo" | "session.redo" => handle_undo_redo(
            controller,
            &context,
            params,
            request.method == "session.undo",
        ),
        "session.jobStatus" => handle_job_status(controller, &context, params),
        "parameter.getState" => {
            let (state, stamp) = controller.parameter_state_with_publication();
            *publication = Some(stamp);
            Ok(serde_json::json!({
                "generation": state.generation,
                "sequence": state.sequence,
                "reset_cancelled": state.reset_cancelled,
                "parameters": parameter_values(state.parameters),
            }))
        }
        "parameter.set" | "parameter.beginGesture" | "parameter.endGesture" => {
            handle_parameter_command(controller, &context, &request.method, params)
        }
        "note.on" | "note.off" | "note.heartbeat" => {
            handle_note_command(controller, &context, request.request_id, &request.method, params)
        }
        "audio.getWaveform" => handle_waveform(controller, params),
        "telemetry.get" => Ok(controller.v3_telemetry()),
        "files.choose" => Err(Fault::from_protocol(ProtocolError::CapabilityUnavailable)),
        "files.status" | "files.release" => handle_selection_query(
            controller,
            params,
            request.method == "files.release",
        ),
        other => Err(Fault::new(
            "unsupportedMethod",
            format!("Unsupported v3 method: {other}"),
        )
        .with_details(serde_json::json!({ "method": other }))),
    }
}

fn handle_apply_patch(
    controller: &mut ParameterController,
    context: &AdmittedContext,
    params: &serde_json::Value,
) -> Result<serde_json::Value, Fault> {
    let session_request_id = req_request_id(params, "sessionRequestId")?;
    let expected_revision = req_u64(params, "expectedRevision", true)?;
    let yaml = params
        .get("yaml")
        .and_then(|v| v.as_str())
        .ok_or_else(|| Fault::new("invalidArguments", "Missing yaml string"))?;
    if yaml.is_empty() {
        return Err(Fault::new("invalidPatch", "Patch YAML must not be empty"));
    }
    if yaml.len() > PATCH_DOCUMENT_BYTES_LIMIT {
        return Err(Fault::from_protocol(ProtocolError::Oversized));
    }
    let job_id = controller
        .v3_admit_patch(
            context,
            session_request_id,
            expected_revision,
            Arc::from(yaml),
        )
        .map_err(Fault::from_parameter)?;
    Ok(serde_json::json!({
        "status": "accepted",
        "jobId": job_id.to_string(),
    }))
}

fn handle_undo_redo(
    controller: &mut ParameterController,
    context: &AdmittedContext,
    params: &serde_json::Value,
    undo: bool,
) -> Result<serde_json::Value, Fault> {
    let session_request_id = req_request_id(params, "sessionRequestId")?;
    let expected_revision = req_u64(params, "expectedRevision", true)?;
    let job_id = controller
        .v3_admit_undo_redo(context, session_request_id, expected_revision, undo)
        .map_err(Fault::from_parameter)?;
    Ok(serde_json::json!({
        "status": "accepted",
        "jobId": job_id.to_string(),
    }))
}

fn handle_job_status(
    controller: &ParameterController,
    context: &AdmittedContext,
    params: &serde_json::Value,
) -> Result<serde_json::Value, Fault> {
    let job_id = if params.get("jobId").is_some() {
        req_request_id(params, "jobId")?
    } else {
        req_request_id(params, "sessionRequestId")?
    };
    controller
        .session_job_status_value(context, job_id)
        .map_err(Fault::from_parameter)
}

fn handle_parameter_command(
    controller: &mut ParameterController,
    context: &AdmittedContext,
    method: &str,
    params: &serde_json::Value,
) -> Result<serde_json::Value, Fault> {
    let parameter_id = params
        .get("parameterId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| Fault::new("invalidArguments", "Missing parameterId"))?
        .to_owned();
    let generation = req_u64(params, "generation", false)?;
    let command = match method {
        "parameter.beginGesture" => EditorCommand::BeginGesture {
            parameter_id,
            generation,
        },
        "parameter.endGesture" => EditorCommand::EndGesture {
            parameter_id,
            generation,
        },
        "parameter.set" => {
            let value = params
                .get("normalizedValue")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| Fault::new("invalidArguments", "Missing finite normalizedValue"))?;
            EditorCommand::SetParameter {
                parameter_id,
                value,
                generation,
            }
        }
        _ => unreachable!(),
    };
    let reply = controller
        .apply_parameter_command(context.attachment_id, &context.snapshot, &command)
        .map_err(Fault::from_parameter)?;
    match reply {
        ParameterReply::Accepted {
            generation,
            sequence,
        } => Ok(serde_json::json!({
            "status": "accepted",
            "generation": generation,
            "sequence": sequence,
        })),
        ParameterReply::State(_) => unreachable!("parameter mutations emit Accepted"),
    }
}

fn handle_note_command(
    controller: &mut ParameterController,
    context: &AdmittedContext,
    request_id: u64,
    method: &str,
    params: &serde_json::Value,
) -> Result<serde_json::Value, Fault> {
    let command = match method {
        "note.on" => {
            let note = req_midi_note(params)?;
            let velocity = params
                .get("velocity")
                .and_then(|v| v.as_f64())
                .filter(|v| v.is_finite() && *v > 0.0 && *v <= 1.0)
                .ok_or_else(|| Fault::new("invalidArguments", "velocity must be in (0, 1]"))?;
            let generation = req_u64(params, "generation", false)?;
            EditorNoteCommand::On {
                note,
                velocity,
                generation,
            }
        }
        "note.off" => {
            let note = req_midi_note(params)?;
            let generation = req_u64(params, "generation", false)?;
            EditorNoteCommand::Off { note, generation }
        }
        "note.heartbeat" => EditorNoteCommand::Heartbeat,
        _ => unreachable!(),
    };
    controller
        .apply_editor_note_context(context, request_id, command, Instant::now())
        .map_err(Fault::from_parameter)?;
    Ok(serde_json::json!({ "accepted": true }))
}

fn handle_waveform(
    controller: &ParameterController,
    params: &serde_json::Value,
) -> Result<serde_json::Value, Fault> {
    let source_index = params
        .get("sourceIndex")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| Fault::new("invalidArguments", "Missing sourceIndex"))?;
    let source_index = usize::try_from(source_index)
        .map_err(|_| Fault::new("invalidArguments", "sourceIndex out of range"))?;
    let channel = params
        .get("channel")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let channel = u16::try_from(channel)
        .map_err(|_| Fault::new("invalidArguments", "channel out of range"))?;
    let start_frame = opt_u64(params, "startFrame")?.unwrap_or(0);
    let end_frame = opt_u64(params, "endFrame")?;
    let bucket_count = params
        .get("buckets")
        .and_then(|v| v.as_u64())
        .unwrap_or(512);
    let bucket_count = usize::try_from(bucket_count)
        .map_err(|_| Fault::new("invalidArguments", "buckets out of range"))?;
    controller
        .v3_waveform(source_index, channel, start_frame, end_frame, bucket_count)
        .map_err(Fault::from_parameter)
}

fn handle_selection_query(
    controller: &mut ParameterController,
    params: &serde_json::Value,
    release: bool,
) -> Result<serde_json::Value, Fault> {
    let selection_id = req_u64(params, "selectionId", false)?;
    controller
        .selection_status_result(selection_id, release)
        .map_err(Fault::from_protocol)
}

fn req_midi_note(params: &serde_json::Value) -> Result<u8, Fault> {
    let note = params
        .get("note")
        .and_then(|v| v.as_u64())
        .filter(|n| *n <= 127)
        .ok_or_else(|| Fault::new("invalidArguments", "note must be an integer 0..=127"))?;
    Ok(note as u8)
}

fn req_request_id(params: &serde_json::Value, key: &str) -> Result<RequestId, Fault> {
    Ok(RequestId(req_u64(params, key, false)?))
}

fn req_u64(params: &serde_json::Value, key: &str, allow_zero: bool) -> Result<u64, Fault> {
    let raw = params
        .get(key)
        .ok_or_else(|| Fault::new("invalidArguments", format!("Missing parameter '{key}'")))?;
    parse_u64_value(raw, allow_zero, key)
}

fn opt_u64(params: &serde_json::Value, key: &str) -> Result<Option<u64>, Fault> {
    match params.get(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(raw) => parse_u64_value(raw, true, key).map(Some),
    }
}

fn parse_u64_value(raw: &serde_json::Value, allow_zero: bool, key: &str) -> Result<u64, Fault> {
    let parsed = if let Some(n) = raw.as_u64() {
        n
    } else if let Some(s) = raw.as_str() {
        if s == "0" {
            0
        } else {
            EditorProtocol::parse_decimal_id(s)
                .map_err(|_| Fault::new("invalidArguments", format!("Invalid decimal '{key}'")))?
        }
    } else {
        return Err(Fault::new("invalidArguments", format!("Expected u64 for '{key}'")));
    };
    if !allow_zero && parsed == 0 {
        return Err(Fault::new("invalidArguments", format!("'{key}' must be nonzero")));
    }
    Ok(parsed)
}
