//! Projects as YAML. The structures here are the file format: names are the keys,
//! numbers count from 1 as they do on the panel, and lengths are in steps.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::pattern::*;

const VERSION: u32 = 1;
/// Enough decimals to tell ticks apart, and few enough to read.
const STEP_DECIMALS: f64 = 10_000.0;
pub const MAX_PLUGINS: usize = 8;

/// One plugin of a track's chain. The app finds and runs it; `state` names a file
/// beside the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plugin {
    pub name: String,
    /// `CLAP` or `VST3`.
    pub format: String,
    pub file: String,
    /// Which plugin, as one file can hold several. A file written by hand can
    /// leave it out, and then the name decides.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub bypassed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// A knob that sets a plugin parameter instead of sending its controller to the chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    pub knob: usize,
    pub plugin: usize,
    pub parameter: String,
}

/// What the app keeps for each track, beside the `Song`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chain {
    #[serde(default)]
    pub plugins: Vec<Plugin>,
    #[serde(default)]
    pub assignments: Vec<Assignment>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub song: Song,
    pub place: Place,
    pub chains: [Chain; TRACKS],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRoot {
    groovebox: u32,
    #[serde(default = "default_tempo")]
    tempo: f64,
    #[serde(default = "default_swing")]
    swing: f64,
    #[serde(default = "default_true")]
    quantise: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    click: bool,
    #[serde(default = "default_number", skip_serializing_if = "is_first")]
    selected_track: usize,
    #[serde(default = "default_number", skip_serializing_if = "is_first")]
    selected_pattern: usize,
    /// Whether Play goes through the arrangement.
    #[serde(default, skip_serializing_if = "is_default")]
    play_arrangement: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    arrangement: Vec<FileSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tracks: Vec<FileTrack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    patterns: Vec<FilePattern>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileSection {
    pattern: usize,
    /// How many times the pattern plays.
    #[serde(default = "default_repeats", skip_serializing_if = "is_once")]
    repeats: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileTrack {
    track: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channel: Option<u8>,
    #[serde(default = "default_volume", skip_serializing_if = "is_full_volume")]
    volume: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    muted: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    knobs: Vec<FileKnob>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    plugins: Vec<Plugin>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    assignments: Vec<Assignment>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileKnob {
    knob: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cc: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<u8>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePattern {
    pattern: usize,
    tracks: Vec<FileTrackPattern>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileTrackPattern {
    track: usize,
    #[serde(default = "default_length")]
    length: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steps: Vec<FileStep>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileStep {
    step: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    notes: Vec<FileNote>,
    /// Values stored on this step, by knob number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    knobs: BTreeMap<usize, u8>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileNote {
    note: u8,
    #[serde(default = "default_velocity")]
    velocity: u8,
    /// In steps.
    #[serde(default = "default_note_length", skip_serializing_if = "is_one_step")]
    length: f64,
    /// How late, in steps. Negative is early.
    #[serde(default, skip_serializing_if = "is_default")]
    late: f64,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}
fn is_full_volume(volume: &f64) -> bool {
    *volume == default_volume()
}
fn is_one_step(length: &f64) -> bool {
    *length == default_note_length()
}
fn is_first(number: &usize) -> bool {
    *number == default_number()
}
fn is_once(repeats: &usize) -> bool {
    *repeats == default_repeats()
}
fn default_repeats() -> usize {
    1
}
fn default_number() -> usize {
    1
}
fn default_tempo() -> f64 {
    DEFAULT_TEMPO
}
fn default_swing() -> f64 {
    MIN_SWING
}
fn default_true() -> bool {
    true
}
fn default_volume() -> f64 {
    1.0
}
fn default_length() -> u8 {
    STEPS_PER_PAGE as u8
}
fn default_velocity() -> u8 {
    DEFAULT_VELOCITY
}
fn default_note_length() -> f64 {
    1.0
}

fn to_steps(ticks: i64) -> f64 {
    (ticks as f64 / TICKS_PER_STEP as f64 * STEP_DECIMALS).round() / STEP_DECIMALS
}
fn to_ticks(steps: f64) -> f64 {
    (steps * TICKS_PER_STEP as f64).round()
}

/// Refuses a value outside `low..=high` with a message that says where it is.
fn check<T: PartialOrd + std::fmt::Display>(
    place: &str,
    name: &str,
    value: T,
    low: T,
    high: T,
) -> Result<T, String> {
    if value >= low && value <= high {
        Ok(value)
    } else {
        let place = if place.is_empty() {
            ""
        } else {
            &format!("{place}: ")
        };
        Err(format!(
            "{place}{name} is {value}, but must be {low} to {high}"
        ))
    }
}

/// Turns a number that counts from 1 into an index, and refuses it a second time.
fn index(
    place: &str,
    name: &str,
    number: usize,
    count: usize,
    used: &mut Vec<usize>,
) -> Result<usize, String> {
    check(place, name, number, 1, count)?;
    if used.contains(&number) {
        return Err(format!("{name} {number} is given twice"));
    }
    used.push(number);
    Ok(number - 1)
}

impl Project {
    pub fn to_yaml(&self) -> String {
        let defaults = Song::default();
        let song = &self.song;
        let tracks = song
            .tracks
            .iter()
            .zip(&self.chains)
            .enumerate()
            .filter(|(index, (track, chain))| {
                **track != defaults.tracks[*index] || **chain != Chain::default()
            })
            .map(|(index, (track, chain))| write_track(index, track, chain))
            .collect();
        let patterns = song
            .patterns
            .iter()
            .enumerate()
            .filter(|(_, pattern)| **pattern != Pattern::default())
            .map(|(index, pattern)| write_pattern(index, pattern))
            .collect();
        let file = FileRoot {
            groovebox: VERSION,
            tempo: song.tempo,
            swing: song.swing,
            quantise: song.quantise,
            click: self.place.click,
            selected_track: self.place.track + 1,
            selected_pattern: self.place.pattern + 1,
            play_arrangement: self.place.following,
            arrangement: song
                .arrangement
                .iter()
                .map(|section| FileSection {
                    pattern: usize::from(section.pattern) + 1,
                    repeats: section.repeats.into(),
                })
                .collect(),
            tracks,
            patterns,
        };
        serde_yaml::to_string(&file).expect("the file format has only plain values")
    }

    pub fn from_yaml(yaml: &str) -> Result<Self, String> {
        let file: FileRoot = serde_yaml::from_str(yaml).map_err(|error| error.to_string())?;
        if file.groovebox != VERSION {
            return Err(format!(
                "groovebox is {}, but this app reads version {VERSION}",
                file.groovebox
            ));
        }
        let mut project = Self::default();
        project.song.tempo = check("", "tempo", file.tempo, MIN_TEMPO, MAX_TEMPO)?;
        project.song.swing = check("", "swing", file.swing, MIN_SWING, MAX_SWING)?;
        project.song.quantise = file.quantise;
        project.place = Place {
            track: check("", "selected_track", file.selected_track, 1, TRACKS)? - 1,
            pattern: check("", "selected_pattern", file.selected_pattern, 1, PATTERNS)? - 1,
            click: file.click,
            following: file.play_arrangement,
        };
        check(
            "",
            "arrangement length",
            file.arrangement.len(),
            0,
            MAX_SECTIONS,
        )?;
        for (index, section) in file.arrangement.iter().enumerate() {
            let place = format!("section {}", index + 1);
            project.song.arrangement.push(Section {
                pattern: check(&place, "pattern", section.pattern, 1, PATTERNS)? as u8 - 1,
                repeats: check(&place, "repeats", section.repeats, 1, MAX_REPEATS.into())? as u8,
            });
        }
        let mut used = Vec::new();
        for track in file.tracks {
            let index = index("", "track", track.track, TRACKS, &mut used)?;
            read_track(
                track,
                &mut project.song.tracks[index],
                &mut project.chains[index],
            )?;
        }
        used.clear();
        for pattern in file.patterns {
            let index = index("", "pattern", pattern.pattern, PATTERNS, &mut used)?;
            read_pattern(pattern, &mut project.song.patterns[index])?;
        }
        Ok(project)
    }
}

fn write_track(index: usize, track: &Track, chain: &Chain) -> FileTrack {
    let defaults = &Song::default().tracks[index];
    let knobs = track.knobs.iter().zip(defaults.knobs).enumerate();
    FileTrack {
        track: index + 1,
        channel: Some(track.channel + 1),
        // Through text, so that 0.8 is not written as 0.800000011920929.
        volume: track.volume.to_string().parse().unwrap_or(default_volume()),
        muted: track.muted,
        knobs: knobs
            .filter(|(_, (knob, default))| *knob != default)
            .map(|(index, (knob, _))| FileKnob {
                knob: index + 1,
                cc: Some(knob.controller),
                value: knob.value,
            })
            .collect(),
        plugins: chain.plugins.clone(),
        assignments: chain.assignments.clone(),
    }
}

fn read_track(file: FileTrack, track: &mut Track, chain: &mut Chain) -> Result<(), String> {
    let place = format!("track {}", file.track);
    if let Some(channel) = file.channel {
        track.channel = check(&place, "channel", channel, 1, CHANNELS)? - 1;
    }
    track.volume = check(&place, "volume", file.volume, 0.0, 1.0)? as f32;
    track.muted = file.muted;
    let mut used = Vec::new();
    for knob in file.knobs {
        let place = format!("{place}, knob {}", knob.knob);
        let target = &mut track.knobs[index(&place, "knob", knob.knob, KNOBS, &mut used)?];
        if let Some(cc) = knob.cc {
            target.controller = check(&place, "cc", cc, 0, MIDI_MAX)?;
        }
        if let Some(value) = knob.value {
            target.value = Some(check(&place, "value", value, 0, MIDI_MAX)?);
        }
    }
    check(
        &place,
        "the number of plugins",
        file.plugins.len(),
        0,
        MAX_PLUGINS,
    )?;
    used.clear();
    for assignment in &file.assignments {
        index(&place, "assigned knob", assignment.knob, KNOBS, &mut used)?;
        if assignment.plugin == 0 || assignment.plugin > file.plugins.len() {
            return Err(format!(
                "{place}: knob {} is assigned to plugin {}, which the track does not have",
                assignment.knob, assignment.plugin
            ));
        }
    }
    chain.plugins = file.plugins;
    chain.assignments = file.assignments;
    Ok(())
}

fn write_pattern(index: usize, pattern: &Pattern) -> FilePattern {
    let tracks = pattern.tracks.iter().enumerate();
    FilePattern {
        pattern: index + 1,
        tracks: tracks
            .filter(|(_, track)| **track != TrackPattern::default())
            .map(|(index, track)| FileTrackPattern {
                track: index + 1,
                length: track.length,
                steps: track
                    .steps
                    .iter()
                    .enumerate()
                    .filter(|(_, step)| !step.is_empty())
                    .map(|(index, step)| write_step(index, step))
                    .collect(),
            })
            .collect(),
    }
}

fn write_step(index: usize, step: &Step) -> FileStep {
    let locks = step.locks.iter().enumerate();
    FileStep {
        step: index + 1,
        notes: step
            .notes()
            .iter()
            .map(|note| FileNote {
                note: note.key,
                velocity: note.velocity,
                length: to_steps(note.ticks.into()),
                late: to_steps(note.nudge.into()),
            })
            .collect(),
        knobs: locks
            .filter_map(|(index, lock)| lock.map(|value| (index + 1, value)))
            .collect(),
    }
}

fn read_pattern(file: FilePattern, pattern: &mut Pattern) -> Result<(), String> {
    let pattern_place = format!("pattern {}", file.pattern);
    let mut used = Vec::new();
    for track in file.tracks {
        let target =
            &mut pattern.tracks[index(&pattern_place, "track", track.track, TRACKS, &mut used)?];
        let place = format!("{pattern_place}, track {}", track.track);
        target.length = check(&place, "length", track.length, 1, MAX_STEPS as u8)?;
        let mut used = Vec::new();
        for step in track.steps {
            let index = index(&place, "step", step.step, MAX_STEPS, &mut used)?;
            read_step(
                &format!("{place}, step {}", step.step),
                step,
                &mut target.steps[index],
            )?;
        }
    }
    Ok(())
}

fn read_step(place: &str, file: FileStep, step: &mut Step) -> Result<(), String> {
    check(
        place,
        "the number of notes",
        file.notes.len(),
        0,
        NOTES_PER_STEP,
    )?;
    for note in file.notes {
        let longest = MAX_STEPS as f64;
        let shortest = to_steps(1);
        let (earliest, latest) = (to_steps(MIN_NUDGE.into()), to_steps(MAX_NUDGE.into()));
        step.put(Note {
            key: check(place, "note", note.note, 0, MIDI_MAX)?,
            velocity: check(place, "velocity", note.velocity, 1, MIDI_MAX)?,
            nudge: to_ticks(check(place, "late", note.late, earliest, latest)?) as i8,
            ticks: to_ticks(check(place, "length", note.length, shortest, longest)?) as u16,
        });
    }
    for (knob, value) in file.knobs {
        let knob = check(place, "knob", knob, 1, KNOBS)?;
        step.locks[knob - 1] = Some(check(place, "knob value", value, 0, MIDI_MAX)?);
    }
    Ok(())
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
