//! Signed reference digests of every checked-in graph document, rendered through
//! the kernel path (`define-modulation-semantics` tasks 1.3 and 6.3).
//!
//! The test re-renders each document listed in the baseline artifact and reports
//! every line that differs. Re-record only for a difference that is listed, with
//! its cause, in the change that causes it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::TimedInputEvent;
use crate::graph::{PortDirection, SignalType};
use crate::graph_processor::render_kernel_offline_named_with_inputs;
use crate::kernel::document::{KernelPatch, load_kernel_patch_file};
use crate::kernel::{ChannelCount, Port};
use crate::module_reference::{LIB_MACRO, MacroRoots};
use crate::patch::RenderSettings;
use crate::preparation::{
    HostBuses, PreparationContext, prepare_kernel_patch_for_planar_host_with_context,
};
use crate::sample::PreparedSamplerAssets;
use crate::script::ScriptEvent;

/// Set to re-record the baseline from the current renderer. That run fails, so
/// the variable cannot stay set unnoticed.
const UPDATE_BASELINE_ENV: &str = "DANDRUM_UPDATE_RENDER_BASELINE";
const BASELINE_PATH: &str = "tests/fixtures/modulation-baseline/render-digests.txt";
/// Repository directories searched for graph documents when recording.
const DOCUMENT_ROOTS: [&str; 6] = [
    "examples",
    "tests/fixtures",
    "spikes/filter-ui",
    "src/clap-adapter/fixtures",
    "src/rust-engine/module-library",
    "src/rust-engine/tests/fixtures",
];
const MODULE_LIBRARY_DIRECTORY: &str = "module-library";
const SKIPPED_DIRECTORY: &str = "node_modules";
/// The first rate is used unless a document's sample was recorded at another.
const SAMPLE_RATES_HZ: [u32; 2] = [48_000, 22_050];
/// No longer than the shortest checked-in feedback delay.
const BLOCK_FRAMES: u32 = 128;
const DURATION_FRAMES: u64 = 12_288;
const VELOCITY: u8 = 100;
/// `(frame, note, held frames)`: the drum map, then two chromatic notes.
const NOTES: [(u64, u8, u64); 6] = [
    (0, 36, 2_048),
    (1_024, 38, 2_048),
    (2_048, 42, 1_024),
    (3_072, 46, 4_096),
    (4_096, 60, 3_072),
    (6_144, 72, 3_072),
];
/// Period of the signed ramp fed to every root audio input.
const INPUT_RAMP_FRAMES: u64 = 64;
/// FNV-1a, 64 bit.
const HASH_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const HASH_PRIME: u64 = 0x0100_0000_01b3;

/// What a render feeds the public control inputs that declare a range.
#[derive(Clone, Copy)]
enum Controls {
    Defaults,
    Minimum,
    Maximum,
}

impl Controls {
    const ALL: [Self; 3] = [Self::Defaults, Self::Minimum, Self::Maximum];

    fn name(self) -> &'static str {
        match self {
            Self::Defaults => "defaults",
            Self::Minimum => "controls-min",
            Self::Maximum => "controls-max",
        }
    }

    fn value(self, port: &Port) -> Option<f64> {
        let control = port.control_default()?;
        match self {
            Self::Defaults => None,
            Self::Minimum => control.min(),
            Self::Maximum => control.max(),
        }
    }
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect_documents(directory: &Path, documents: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("document directory is readable") {
        let path = entry.expect("directory entry is readable").path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|name| name != SKIPPED_DIRECTORY)
            {
                collect_documents(&path, documents);
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "yml")
            && fs::read_to_string(&path)
                .expect("document is readable")
                .lines()
                .any(|line| line.starts_with("modules:"))
        {
            documents.push(path);
        }
    }
}

fn channel_count(port: &Port) -> Option<usize> {
    match port.channels() {
        ChannelCount::Literal(channels) => Some(*channels as usize),
        ChannelCount::Param(_) => None,
    }
}

fn events() -> Vec<TimedInputEvent> {
    let mut events: Vec<(u64, ScriptEvent)> = NOTES
        .iter()
        .flat_map(|&(frame, note, held)| {
            [
                (
                    frame,
                    ScriptEvent::NoteOn {
                        note,
                        velocity: VELOCITY,
                    },
                ),
                (frame + held, ScriptEvent::NoteOff { note }),
            ]
        })
        .collect();
    events.sort_by_key(|(frame, _)| *frame);
    events
        .into_iter()
        .map(|(frame, event)| TimedInputEvent::new(frame, event))
        .collect()
}

fn digest(samples: &[f32]) -> String {
    let hash = samples
        .iter()
        .flat_map(|sample| sample.to_bits().to_le_bytes())
        .fold(HASH_OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(HASH_PRIME)
        });
    let minimum = samples.iter().copied().fold(0.0_f32, f32::min);
    let maximum = samples.iter().copied().fold(0.0_f32, f32::max);
    let sum: f64 = samples.iter().map(|&sample| f64::from(sample)).sum();
    format!("hash={hash:016x} min={minimum:.6} max={maximum:.6} sum={sum:.6}")
}

fn render(
    patch: &KernelPatch,
    directory: &Path,
    controls: Controls,
    sample_rate_hz: u32,
) -> Result<String, String> {
    let settings = RenderSettings {
        sample_rate_hz,
        block_size_frames: BLOCK_FRAMES,
        duration_frames: DURATION_FRAMES,
    };
    let mut buses = HostBuses::new();
    let mut inputs = BTreeMap::new();
    for port in patch.root().ports() {
        let Some(channels) = channel_count(port) else {
            continue;
        };
        if port.direction() == PortDirection::Output {
            buses = buses.with_output(port.name(), channels);
            continue;
        }
        let signal: Option<Vec<f32>> = match port.signal_type() {
            SignalType::Audio => Some(
                (0..DURATION_FRAMES)
                    .map(|frame| {
                        (frame % INPUT_RAMP_FRAMES) as f32 / INPUT_RAMP_FRAMES as f32 - 0.5
                    })
                    .collect(),
            ),
            SignalType::Control => controls
                .value(port)
                .map(|value| vec![value as f32; DURATION_FRAMES as usize]),
            SignalType::Event => None,
        };
        if let Some(signal) = signal {
            buses = buses.with_input(port.name(), channels);
            inputs.insert(port.name().to_string(), vec![signal; channels]);
        }
    }
    let prepared = prepare_kernel_patch_for_planar_host_with_context(
        patch,
        &settings,
        &buses,
        &PreparationContext::new(directory, sample_rate_hz).with_macro_roots(
            MacroRoots::new().with_root(
                LIB_MACRO,
                Path::new(env!("CARGO_MANIFEST_DIR")).join(MODULE_LIBRARY_DIRECTORY),
            ),
        ),
    )
    .map_err(|error| {
        let codes: BTreeSet<&str> = error
            .diagnostics()
            .errors()
            .map(|diagnostic| diagnostic.error_code())
            .collect();
        format!(
            "unprepared {}",
            codes.into_iter().collect::<Vec<_>>().join(",")
        )
    })?;
    let outputs = render_kernel_offline_named_with_inputs(
        &prepared,
        events(),
        &PreparedSamplerAssets::empty(),
        &inputs,
    )
    .map_err(|error| format!("unrendered {error}"))?;
    Ok(outputs
        .iter()
        .flat_map(|(name, channels)| {
            channels
                .iter()
                .enumerate()
                .map(move |(channel, samples)| format!("{name}[{channel}] {}", digest(samples)))
        })
        .collect::<Vec<_>>()
        .join("; "))
}

/// One baseline line per control variant of the document at `relative`.
fn document_lines(relative: &str) -> Vec<String> {
    let path = repository_root().join(relative);
    let patch = match load_kernel_patch_file(&path) {
        Ok(patch) => patch,
        Err(diagnostics) => {
            let codes: BTreeSet<&str> = diagnostics
                .errors()
                .map(|diagnostic| diagnostic.error_code())
                .collect();
            return vec![format!(
                "{relative}\tunloaded\t{}",
                codes.into_iter().collect::<Vec<_>>().join(",")
            )];
        }
    };
    let directory = path.parent().expect("a document has a directory");
    Controls::ALL
        .into_iter()
        .map(|controls| {
            let [preferred, fallback] = SAMPLE_RATES_HZ;
            let result = render(&patch, directory, controls, preferred)
                .or_else(|reason| render(&patch, directory, controls, fallback).map_err(|_| reason))
                .unwrap_or_else(|reason| reason);
            format!("{relative}\t{}\t{result}", controls.name())
        })
        .collect()
}

fn recorded_documents() -> Vec<String> {
    let root = repository_root();
    let mut documents = Vec::new();
    for directory in DOCUMENT_ROOTS {
        collect_documents(&root.join(directory), &mut documents);
    }
    let mut relative: Vec<String> = documents
        .iter()
        .map(|path| {
            path.strip_prefix(&root)
                .expect("documents are under the repository")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    relative.sort();
    relative
}

#[test]
fn checked_in_documents_render_as_recorded_in_the_baseline() {
    let baseline_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(BASELINE_PATH);
    if std::env::var_os(UPDATE_BASELINE_ENV).is_some() {
        let lines: Vec<String> = recorded_documents()
            .iter()
            .flat_map(|document| document_lines(document))
            .collect();
        fs::write(&baseline_path, lines.join("\n") + "\n").expect("baseline is writable");
        panic!(
            "the baseline was re-recorded, so this run compared nothing; review the diff of \
             {BASELINE_PATH}, then unset {UPDATE_BASELINE_ENV} and run again"
        );
    }

    let baseline = fs::read_to_string(&baseline_path).expect("baseline exists");
    let documents: BTreeSet<&str> = baseline
        .lines()
        .filter_map(|line| line.split('\t').next())
        .collect();
    let rendered: BTreeSet<String> = documents
        .iter()
        .flat_map(|document| document_lines(document))
        .collect();
    let recorded: BTreeSet<String> = baseline.lines().map(str::to_string).collect();
    let differences: Vec<String> = recorded
        .difference(&rendered)
        .map(|line| format!("- {line}"))
        .chain(
            rendered
                .difference(&recorded)
                .map(|line| format!("+ {line}")),
        )
        .collect();

    assert!(
        differences.is_empty(),
        "every recorded document must render as before, because a change in sound has to be \
         listed and resolved (set {UPDATE_BASELINE_ENV} only then):\n{}",
        differences.join("\n")
    );
}
