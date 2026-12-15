use dandrum_trigger_host::{
    SampleRate, TriggerHostConfiguration,
    editor_bridge::browser_request,
    editor_commands::{NativeSelectionAdmission, dispatch, dispatch_with_publication},
    parameters::{ParameterController, SessionJobProgress, SessionServiceWake},
};
use serde_json::{Value, json};
use std::{num::NonZeroU64, path::PathBuf, sync::Arc};

struct NoopWake;
impl SessionServiceWake for NoopWake {
    fn request_service(&self) {}
}

fn write_pcm_wav(path: &std::path::Path, channels: u16, sample_rate: u32, frames: usize, amplitude: i16) {
    let block_align = channels * 2;
    let byte_rate = sample_rate * u32::from(block_align);
    let data_bytes = (frames * usize::from(block_align)) as u32;
    let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    for frame in 0..frames {
        let sign = if (frame / 16) % 2 == 0 { 1 } else { -1 };
        let sample = amplitude.saturating_mul(sign);
        for _ in 0..channels {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
    }
    std::fs::write(path, bytes).unwrap();
}

fn simple_sampler_yaml(gain_db: f64) -> String {
    format!(
        r#"metadata: {{ name: Simple Sampler }}
instrument: {{ id: dandrum.simple-sampler, preset_schema_version: 1 }}
assets:
  sample_sources:
    - id: sample
      path: assets/sample.wav
      regions:
        - {{ id: main, start_frame: 0, end_frame: 4096 }}
  sample_maps:
    - id: main_map
      zones:
        - {{ id: main_zone, region: sample.main, key_range: [0, 127], velocity_range: [1, 127], gain_db: {gain_db} }}
ports:
  - {{ name: pitch_ratio, direction: input, signal: control, channels: 1, default: 1, min: 0.25, max: 4, maps_to: player.pitch_ratio }}
  - {{ name: start_offset, direction: input, signal: control, channels: 1, default: 0, min: 0, max: 1, maps_to: player.start_offset }}
  - {{ name: level, direction: input, signal: control, channels: 1, default: 1, min: 0, max: 2, maps_to: player.level }}
  - {{ name: pan, direction: input, signal: control, channels: 1, default: 0, min: -1, max: 1, maps_to: player.pan }}
  - {{ name: master, direction: output, signal: audio, channels: 2, maps_from: player.audio }}
preset_surface:
  parameters:
    - {{ name: sampler.pitch_ratio, maps_to: pitch_ratio }}
    - {{ name: sampler.start_offset, maps_to: start_offset }}
    - {{ name: sampler.level, maps_to: level }}
    - {{ name: sampler.pan, maps_to: pan }}
modules:
  - {{ id: midi, type: midi_input }}
  - {{ id: player, type: sample_map_player, static: {{ sample_map: main_map, channels: 2, max_voices: 8 }} }}
connections:
  - {{ from: midi.events, to: player.note }}
"#
    )
}

fn call_v3(
    host: &mut ParameterController,
    attachment: &str,
    request_id: u64,
    method: &str,
    params: Value,
) -> (Value, Option<u64>) {
    let id = request_id.to_string();
    let frame = json!({
        "version": 3,
        "attachmentId": attachment,
        "requestId": id,
        "method": method,
        "params": params,
    })
    .to_string();
    let (reply, publication) = dispatch_with_publication(host, attachment, &id, &frame).unwrap();
    (serde_json::from_str(&reply).unwrap(), publication)
}

fn pump_job(host: &mut ParameterController) {
    for _ in 0..8 {
        if let Some(work) = host.take_session_preparation() {
            host.submit_session_completion(work.prepare()).unwrap();
        }
        if host.service_session_jobs().unwrap() == SessionJobProgress::Completed {
            return;
        }
    }
    panic!("session job did not complete");
}

#[test]
fn v3_simple_sampler_serves_waveforms_meters_parameters_notes_undo_and_faults() {
    let package = tempfile::tempdir().unwrap();
    let assets_dir = package.path().join("instrument/assets");
    std::fs::create_dir_all(&assets_dir).unwrap();
    write_pcm_wav(&assets_dir.join("sample.wav"), 2, 48_000, 4096, 16_000);

    let (mut host, mut audio) = ParameterController::open_with_document_and_root(
        package.path(),
        &simple_sampler_yaml(0.0),
        TriggerHostConfiguration {
            sample_rate_hz: SampleRate::new(48_000.0).unwrap(),
            max_block_frames: 64,
        },
        NonZeroU64::new(77).unwrap(),
        32,
        16,
    )
    .unwrap();
    let v3_attachment = host.attach_editor().unwrap().attachment_id;
    let v1_attachment = host.attach_editor().unwrap().attachment_id;

    // 1. session.get returns 4 parameters, real source/map, and latency summary
    let (session_reply, _) = call_v3(&mut host, &v3_attachment, 1, "session.get", json!({}));
    assert_eq!(session_reply["version"], 3);
    assert_eq!(session_reply["status"], "ok");
    let params = session_reply["result"]["document"]["parameters"]
        .as_array()
        .unwrap();
    assert_eq!(params.len(), 4);
    assert_eq!(
        session_reply["result"]["document"]["latency"]["totalSamples"],
        0
    );
    assert_eq!(
        session_reply["result"]["document"]["latency"]["sampleRateHz"],
        48_000.0
    );
    let generation = session_reply["result"]["document"]["generation"]
        .as_u64()
        .unwrap();
    let revision = session_reply["result"]["connection"]["revision"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. audio.getWaveform returns signed min/max buckets from real WAV
    let (wave_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        2,
        "audio.getWaveform",
        json!({ "sourceIndex": 0, "channel": 0, "buckets": 32 }),
    );
    assert_eq!(wave_reply["status"], "ok");
    let buckets = wave_reply["result"]["buckets"].as_array().unwrap();
    assert_eq!(buckets.len(), 32);
    assert!(buckets.iter().any(|b| b["max"].as_f64().unwrap() > 0.25));
    assert!(buckets.iter().any(|b| b["min"].as_f64().unwrap() < -0.25));

    // 3. note.on + audio.process + telemetry.get live stereo peaks + reset on read
    let (note_on_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        3,
        "note.on",
        json!({ "note": 60, "velocity": 1.0, "generation": generation }),
    );
    assert_eq!(note_on_reply["status"], "ok");
    let mut left = vec![0.0_f32; 64];
    let mut right = vec![0.0_f32; 64];
    audio.process(&mut left, &mut right).unwrap();
    assert!(left.iter().any(|s| s.abs() > 0.1));

    let (telemetry_hot, _) = call_v3(&mut host, &v3_attachment, 4, "telemetry.get", json!({}));
    assert_eq!(telemetry_hot["status"], "ok");
    assert!(
        telemetry_hot["result"]["outputPeaksDb"][0]
            .as_f64()
            .unwrap()
            > -20.0
    );
    let (telemetry_reset, _) = call_v3(&mut host, &v3_attachment, 5, "telemetry.get", json!({}));
    assert_eq!(telemetry_reset["result"]["outputPeaksDb"], json!([-90.0, -90.0]));

    let (hb_reply, _) = call_v3(&mut host, &v3_attachment, 6, "note.heartbeat", json!({}));
    assert_eq!(hb_reply["status"], "ok");
    let (off_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        7,
        "note.off",
        json!({ "note": 60, "generation": generation }),
    );
    assert_eq!(off_reply["status"], "ok");

    // 4. parameter gesture + set + getState with publication stamp
    let (begin_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        8,
        "parameter.beginGesture",
        json!({ "parameterId": "sampler.level", "generation": generation }),
    );
    assert_eq!(begin_reply["status"], "ok");
    let (set_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        9,
        "parameter.set",
        json!({ "parameterId": "sampler.level", "normalizedValue": 0.75, "generation": generation }),
    );
    assert_eq!(set_reply["status"], "ok");
    let (state_reply, pub_stamp) = call_v3(&mut host, &v3_attachment, 10, "parameter.getState", json!({}));
    assert_eq!(state_reply["status"], "ok");
    assert!(pub_stamp.is_some());
    let (end_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        11,
        "parameter.endGesture",
        json!({ "parameterId": "sampler.level", "generation": generation }),
    );
    assert_eq!(end_reply["status"], "ok");

    // 5. session.applyPatch + session.jobStatus + session.undo + session.redo
    let (patch_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        12,
        "session.applyPatch",
        json!({
            "sessionRequestId": "101",
            "expectedRevision": revision,
            "yaml": simple_sampler_yaml(-6.0),
        }),
    );
    assert_eq!(patch_reply["status"], "ok");
    let job_id = patch_reply["result"]["jobId"].as_str().unwrap().to_string();
    pump_job(&mut host);
    audio.process(&mut left, &mut right).unwrap();
    host.service_quiescent(&mut audio).unwrap();

    let (status_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        13,
        "session.jobStatus",
        json!({ "jobId": job_id }),
    );
    assert_eq!(status_reply["status"], "ok");
    assert_eq!(status_reply["result"]["state"], "completed");
    let rev_after_patch = status_reply["result"]["revision"].as_str().unwrap().to_string();
    assert_ne!(rev_after_patch, revision);

    let (undo_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        14,
        "session.undo",
        json!({ "sessionRequestId": "102", "expectedRevision": rev_after_patch }),
    );
    assert_eq!(undo_reply["status"], "ok");
    pump_job(&mut host);
    host.service_quiescent(&mut audio).unwrap();
    let (session_after_undo, _) = call_v3(&mut host, &v3_attachment, 15, "session.get", json!({}));
    assert_eq!(
        session_after_undo["result"]["document"]["maps"][0]["zones"][0]["gainDb"],
        0.0
    );
    let rev_after_undo = session_after_undo["result"]["connection"]["revision"]
        .as_str()
        .unwrap()
        .to_string();

    let (redo_reply, _) = call_v3(
        &mut host,
        &v3_attachment,
        16,
        "session.redo",
        json!({ "sessionRequestId": "103", "expectedRevision": rev_after_undo }),
    );
    assert_eq!(redo_reply["status"], "ok");
    pump_job(&mut host);
    host.service_quiescent(&mut audio).unwrap();
    let (session_after_redo, _) = call_v3(&mut host, &v3_attachment, 17, "session.get", json!({}));
    assert_eq!(
        session_after_redo["result"]["document"]["maps"][0]["zones"][0]["gainDb"],
        -6.0
    );
    let current_rev = session_after_redo["result"]["connection"]["revision"]
        .as_str()
        .unwrap()
        .to_string();
    let current_gen = session_after_redo["result"]["document"]["generation"]
        .as_u64()
        .unwrap();

    // 6. Invalid YAML returns structured fault without breaking accepted playback
    let (bad_patch, _) = call_v3(
        &mut host,
        &v3_attachment,
        18,
        "session.applyPatch",
        json!({
            "sessionRequestId": "104",
            "expectedRevision": current_rev,
            "yaml": "not: [valid: patch: ::::",
        }),
    );
    assert_eq!(bad_patch["status"], "error");
    assert_eq!(bad_patch["error"]["code"], "invalidPatch");
    assert_eq!(bad_patch["error"]["revision"], current_rev);
    assert_eq!(bad_patch["error"]["generation"], current_gen);

    // Accepted audio still plays cleanly after fault!
    let (note_after_fault, _) = call_v3(
        &mut host,
        &v3_attachment,
        19,
        "note.on",
        json!({ "note": 60, "velocity": 0.8, "generation": current_gen }),
    );
    assert_eq!(note_after_fault["status"], "ok");
    audio.process(&mut left, &mut right).unwrap();
    let (peaks_after_fault, _) = call_v3(&mut host, &v3_attachment, 20, "telemetry.get", json!({}));
    assert!(
        peaks_after_fault["result"]["outputPeaksDb"][0]
            .as_f64()
            .unwrap()
            > -25.0
    );

    // 7. Unknown method + duplicate + conflicting + retired errors
    let (unknown_reply, _) = call_v3(&mut host, &v3_attachment, 21, "nope.method", json!({}));
    assert_eq!(unknown_reply["status"], "error");
    assert_eq!(unknown_reply["error"]["code"], "unsupportedMethod");
    let (dup_reply, _) = call_v3(&mut host, &v3_attachment, 21, "nope.method", json!({}));
    assert_eq!(dup_reply["status"], "error");
    assert_eq!(dup_reply["error"]["code"], "duplicateRequest");
    let (conflict_reply, _) = call_v3(&mut host, &v3_attachment, 21, "telemetry.get", json!({}));
    assert_eq!(conflict_reply["status"], "error");
    assert_eq!(conflict_reply["error"]["code"], "conflictingRequest");
    let (after_skip, _) = call_v3(&mut host, &v3_attachment, 25, "telemetry.get", json!({}));
    assert_eq!(after_skip["status"], "ok");
    let (retired_reply, _) = call_v3(&mut host, &v3_attachment, 23, "telemetry.get", json!({}));
    assert_eq!(retired_reply["status"], "error");
    assert_eq!(retired_reply["error"]["code"], "retiredRequest");

    // 8. Existing v1 protocol continues to work seamlessly on its own attachment
    let v1_reply: Value = serde_json::from_str(
        &dispatch(
            &mut host,
            &v1_attachment,
            "1",
            &json!({"version":1,"attachmentId":v1_attachment,"requestId":"1","method":"getParameterState","args":[]}).to_string(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(v1_reply["version"], 1);
    assert_eq!(v1_reply["status"], "accepted");

    // 9. Native file chooser route via files.choose / files.status / files.release
    host.start_session_worker(Arc::new(NoopWake)).unwrap();
    let choose_wire = json!({
        "version": 3,
        "attachmentId": v3_attachment,
        "requestId": "26",
        "method": "files.choose",
        "params": {},
    })
    .to_string();
    let browser_req = browser_request(&v3_attachment, &choose_wire).unwrap();
    assert!(browser_req.is_native_selection());
    let NativeSelectionAdmission::Ready { permit, reply } =
        dandrum_trigger_host::editor_commands::begin_native_selection(
            &mut host,
            &v3_attachment,
            &browser_req,
        )
        .unwrap()
    else {
        panic!("files.choose should be ready");
    };
    let choose_json: Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(choose_json["status"], "ok");
    let sel_id = choose_json["result"]["selectionId"]
        .as_str()
        .unwrap()
        .to_string();
    host.cancel_sample_selection(&permit).unwrap();
    let (sel_status, _) = call_v3(
        &mut host,
        &v3_attachment,
        27,
        "files.status",
        json!({ "selectionId": sel_id }),
    );
    assert_eq!(sel_status["result"]["phase"], "cancelled");
    let (sel_release, _) = call_v3(
        &mut host,
        &v3_attachment,
        28,
        "files.release",
        json!({ "selectionId": sel_id }),
    );
    assert_eq!(sel_release["result"]["phase"], "released");
}

#[test]
fn v3_session_reports_real_latency_attribution_for_convolution_graph() {
    let package = tempfile::tempdir().unwrap();
    let assets_dir = package.path().join("instrument/assets");
    std::fs::create_dir_all(&assets_dir).unwrap();
    write_pcm_wav(&assets_dir.join("sample.wav"), 1, 48_000, 2048, 12_000);
    let repo_ir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/patches/assets/unit-impulse-48k.wav");
    if repo_ir.exists() {
        std::fs::copy(&repo_ir, assets_dir.join("ir.wav")).unwrap();
    } else {
        write_pcm_wav(&assets_dir.join("ir.wav"), 1, 48_000, 128, 32_767);
    }

    let doc = r#"metadata: { name: Convolved Sampler }
instrument: { id: dandrum.convolved-sampler, preset_schema_version: 1 }
assets:
  sample_sources:
    - id: sample
      path: assets/sample.wav
      regions:
        - { id: main, start_frame: 0, end_frame: 2048 }
  sample_maps:
    - id: main_map
      zones:
        - { id: main_zone, region: sample.main, key_range: [0, 127], velocity_range: [1, 127] }
ports:
  - { name: level, direction: input, signal: control, channels: 1, default: 1, min: 0, max: 2, maps_to: player.level }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: mixer.mix }
preset_surface:
  parameters:
    - { name: sampler.level, maps_to: level }
modules:
  - { id: midi, type: midi_input }
  - { id: player, type: sample_map_player, static: { sample_map: main_map, channels: 2, max_voices: 4 } }
  - id: conv
    type: convolution
    static:
      channels: 2
      impulse_response: { kind: impulse_response, path: assets/ir.wav }
    defaults:
      mix: 1.0
  - { id: mixer, type: audio_mixer, static: { channels: 2 } }
connections:
  - { from: midi.events, to: player.note }
  - { from: player.audio, to: conv.audio_in }
  - { from: conv.audio_out, to: mixer.inputs }
  - { from: player.audio, to: mixer.inputs }
"#;

    let (mut host, _audio) = ParameterController::open_with_document_and_root(
        package.path(),
        doc,
        TriggerHostConfiguration {
            sample_rate_hz: SampleRate::new(48_000.0).unwrap(),
            max_block_frames: 64,
        },
        NonZeroU64::new(88).unwrap(),
        16,
        8,
    )
    .unwrap();
    let attachment = host.attach_editor().unwrap().attachment_id;
    let (session_reply, _) = call_v3(&mut host, &attachment, 1, "session.get", json!({}));
    assert_eq!(session_reply["status"], "ok");
    let latency = &session_reply["result"]["document"]["latency"];
    assert!(latency["totalSamples"].as_u64().unwrap() > 0);
    assert!(latency["totalMs"].as_f64().unwrap() > 0.0);
    let contributors = latency["contributors"].as_array().unwrap();
    assert!(
        contributors
            .iter()
            .any(|c| c["nodeId"] == "conv" && c["criticalPath"] == true)
    );

    let (telemetry, _) = call_v3(&mut host, &attachment, 2, "telemetry.get", json!({}));
    assert_eq!(
        telemetry["result"]["latency"]["totalSamples"],
        latency["totalSamples"]
    );
}

#[test]
fn v3_apply_patch_rejects_unknown_or_oversized_params_without_consuming_replay_budget() {
    let package = tempfile::tempdir().unwrap();
    let assets_dir = package.path().join("instrument/assets");
    std::fs::create_dir_all(&assets_dir).unwrap();
    write_pcm_wav(&assets_dir.join("sample.wav"), 2, 48_000, 4096, 16_000);

    let doc = simple_sampler_yaml(0.0);
    let (mut host, _audio) = ParameterController::open_with_document_and_root(
        package.path(),
        &doc,
        TriggerHostConfiguration {
            sample_rate_hz: SampleRate::new(48_000.0).unwrap(),
            max_block_frames: 64,
        },
        NonZeroU64::new(99).unwrap(),
        16,
        8,
    )
    .unwrap();
    let attachment = host.attach_editor().unwrap().attachment_id;

    let (bad_unknown, _) = call_v3(
        &mut host,
        &attachment,
        1,
        "session.applyPatch",
        json!({
            "sessionRequestId": "10",
            "expectedRevision": 1,
            "yaml": simple_sampler_yaml(0.0),
            "junk": "x".repeat(100_000),
        }),
    );
    assert_eq!(bad_unknown["status"], "error");
    assert_eq!(bad_unknown["error"]["code"], "invalidArguments");

    let (oversized_yaml, _) = call_v3(
        &mut host,
        &attachment,
        1,
        "session.applyPatch",
        json!({
            "sessionRequestId": "11",
            "expectedRevision": 1,
            "yaml": "x".repeat(dandrum_trigger_host::protocol::PATCH_DOCUMENT_BYTES_LIMIT + 1),
        }),
    );
    assert_eq!(oversized_yaml["status"], "error");
    assert_eq!(oversized_yaml["error"]["code"], "oversized");

    // Rejected requests must not have consumed request_id 1 or replay budget.
    let (ok_after, _) = call_v3(&mut host, &attachment, 1, "session.get", json!({}));
    assert_eq!(ok_after["status"], "ok");
}
