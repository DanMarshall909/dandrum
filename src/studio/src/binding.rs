//! What `studio.yaml` binds: a source, through shaping, to a target, at a time. Each part
//! is read here and refused here; `binding_runner` plays them.

use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

const HIGHEST: u8 = 127;
const CHANNELS: u8 = 16;
const MOST_STEPS: u32 = 128;

const SOURCES: &str = "{ control: 74 }, { note: 36 } and { keys: [36, 51] }, each with a channel: 1 to 16 if it is to be one alone";
const SHAPINGS: &str = "toggle, hold, { curve: 2 }, { script: shapes/square.rhai }, { range: [200, 8000] } and { steps: 4 }";
const TARGETS: &str = "{ track: bass, control: cutoff }, { track: bass, note: 36 }, { level: bass }, { mute: bass }, \
                       { value: name }, play, stop and tempo";
const TIMES: &str = "now, beat and bar";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Binding {
    pub source: Source,
    /// From 1 to 16, or any.
    pub channel: Option<u8>,
    pub through: Vec<Shaping>,
    pub target: Target,
    pub when: When,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum Source {
    /// A MIDI control: its value from 0 to 1.
    Control(u8),
    /// A note or pad: how hard it was hit while it is held, and then 0.
    Note(u8),
    /// A range of keys: how far along it the last key is, from 0 to 1.
    Keys(u8, u8),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum Shaping {
    /// On and off in turn, each time the source comes on.
    Toggle,
    /// Fully on while the source is.
    Hold,
    /// Bends 0 to 1 by a power: above 1 moves less at first, below 1 more.
    Curve(f32),
    /// An engine script of the studio, by its path, gives another value from 0 to 1.
    Script(String),
    /// Lays 0 to 1 over values of the target's own.
    Range(f32, f32),
    /// Picks one of this many positions, counted from 1.
    Steps(u32),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind")]
pub enum Target {
    Control { track: String, control: String },
    Note { track: String, note: u8 },
    Level { track: String },
    Mute { track: String },
    Value { name: String },
    Play,
    Stop,
    Tempo,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum When {
    Now,
    Beat,
    Bar,
}

impl Target {
    /// The track it is on, if it is on one.
    pub fn track(&self) -> Option<&str> {
        match self {
            Self::Control { track, .. }
            | Self::Note { track, .. }
            | Self::Level { track }
            | Self::Mute { track } => Some(track),
            _ => None,
        }
    }
}

impl Binding {
    /// Reads one as it is written in `studio.yaml`.
    pub fn read(written: &Value) -> Result<Self, String> {
        let fields = written
            .as_mapping()
            .ok_or_else(|| format!("is {}. Write it as {{ from: …, to: … }}.", show(written)))?;
        only(fields, &["from", "through", "to", "when"])?;
        let (source, channel) = read_source(need(fields, "from", SOURCES)?)?;
        let through = match fields.get("through") {
            None => Vec::new(),
            Some(Value::Sequence(parts)) => {
                parts.iter().map(read_shaping).collect::<Result<_, _>>()?
            }
            Some(other) => vec![read_shaping(other)?],
        };
        let binding = Self {
            source,
            channel,
            through,
            target: read_target(need(fields, "to", TARGETS)?)?,
            when: match fields.get("when").map(|when| when.as_str()) {
                None | Some(Some("now")) => When::Now,
                Some(Some("beat")) => When::Beat,
                Some(Some("bar")) => When::Bar,
                _ => {
                    return Err(format!(
                        "has when: {}. There are {TIMES}.",
                        show(&fields["when"])
                    ));
                }
            },
        };
        binding.check_joined()?;
        Ok(binding)
    }

    /// Refuses parts that cannot be joined.
    fn check_joined(&self) -> Result<(), String> {
        let mut is_unit = true; // from 0 to 1 still
        for part in &self.through {
            if !is_unit {
                return Err("shapes a value after range or steps, which have to come last.".into());
            }
            is_unit = !matches!(part, Shaping::Range(..) | Shaping::Steps(_));
        }
        let is_press = matches!(self.source, Source::Note(_));
        match self.target {
            Target::Note { .. } if matches!(self.source, Source::Control(_)) => Err(
                "plays a note from a control. A note is played from { note: … } or { keys: … }."
                    .into(),
            ),
            Target::Note { .. } if self.when != When::Now => Err(
                "plays a note on the next beat or bar. A note is played at once: leave out when."
                    .into(),
            ),
            Target::Note { .. } | Target::Mute { .. } | Target::Play | Target::Stop if !is_unit => {
                Err("gives a range or steps to a target that is only on or off.".into())
            }
            Target::Note { .. } if !is_press && !self.through.is_empty() => Err(
                "shapes a range of keys that play notes. Each plays as hard as it is hit.".into(),
            ),
            Target::Mute { .. } | Target::Play | Target::Stop
                if matches!(self.source, Source::Keys(..)) =>
            {
                Err("turns something on or off from a range of keys. Use one { note: … }.".into())
            }
            _ => Ok(()),
        }
    }
}

fn read_source(written: &Value) -> Result<(Source, Option<u8>), String> {
    let refuse = || format!("has from: {}. There are {SOURCES}.", show(written));
    let fields = written.as_mapping().ok_or_else(refuse)?;
    let channel = fields.get("channel").map(|channel| {
        midi_number(channel)
            .filter(|channel| (1..=CHANNELS).contains(channel))
            .ok_or_else(|| {
                format!(
                    "has the channel {}. There are 1 to {CHANNELS}.",
                    show(channel)
                )
            })
    });
    let mut parts = fields
        .iter()
        .filter(|(key, _)| key.as_str() != Some("channel"));
    let (Some((key, value)), None) = (parts.next(), parts.next()) else {
        return Err(refuse());
    };
    let source = match key.as_str() {
        Some("control") => midi_number(value).map(Source::Control),
        Some("note") => midi_number(value).map(Source::Note),
        Some("keys") => pair(value, midi_number)
            .filter(|(low, high)| low < high)
            .map(|(low, high)| Source::Keys(low, high)),
        _ => None,
    };
    Ok((source.ok_or_else(refuse)?, channel.transpose()?))
}

fn read_shaping(written: &Value) -> Result<Shaping, String> {
    let refuse = || format!("goes through {}. There are {SHAPINGS}.", show(written));
    let shaping = match (written.as_str(), one_field(written)) {
        (Some("toggle"), _) => Some(Shaping::Toggle),
        (Some("hold"), _) => Some(Shaping::Hold),
        (_, Some(("curve", value))) => number(value)
            .filter(|power| *power > 0.0)
            .map(Shaping::Curve),
        (_, Some(("script", value))) => value.as_str().map(|file| Shaping::Script(file.to_owned())),
        (_, Some(("range", value))) => {
            pair(value, number).map(|(from, to)| Shaping::Range(from, to))
        }
        (_, Some(("steps", value))) => value
            .as_u64()
            .and_then(|steps| u32::try_from(steps).ok())
            .filter(|steps| (2..=MOST_STEPS).contains(steps))
            .map(Shaping::Steps),
        _ => None,
    };
    shaping.ok_or_else(refuse)
}

fn read_target(written: &Value) -> Result<Target, String> {
    let refuse = || format!("has to: {}. There are {TARGETS}.", show(written));
    let name = |value: &Value| {
        value
            .as_str()
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    };
    let target = match (written.as_str(), one_field(written)) {
        (Some("play"), _) => Some(Target::Play),
        (Some("stop"), _) => Some(Target::Stop),
        (Some("tempo"), _) => Some(Target::Tempo),
        (_, Some(("level", track))) => name(track).map(|track| Target::Level { track }),
        (_, Some(("mute", track))) => name(track).map(|track| Target::Mute { track }),
        (_, Some(("value", value))) => name(value).map(|name| Target::Value { name }),
        _ => written
            .as_mapping()
            .filter(|fields| fields.len() == 2)
            .and_then(|fields| {
                let track = name(fields.get("track")?)?;
                match (fields.get("control"), fields.get("note")) {
                    (Some(control), _) => Some(Target::Control {
                        track,
                        control: name(control)?,
                    }),
                    (_, Some(note)) => Some(Target::Note {
                        track,
                        note: midi_number(note)?,
                    }),
                    _ => None,
                }
            }),
    };
    target.ok_or_else(refuse)
}

fn only(fields: &Mapping, known: &[&str]) -> Result<(), String> {
    match fields
        .keys()
        .find(|key| !key.as_str().is_some_and(|key| known.contains(&key)))
    {
        Some(key) => Err(format!(
            "has the key {}. The keys are {}.",
            show(key),
            known.join(", ")
        )),
        None => Ok(()),
    }
}

fn need<'a>(fields: &'a Mapping, key: &str, accepted: &str) -> Result<&'a Value, String> {
    fields
        .get(key)
        .ok_or_else(|| format!("has no {key}. There are {accepted}."))
}

fn one_field(written: &Value) -> Option<(&str, &Value)> {
    let fields = written.as_mapping().filter(|fields| fields.len() == 1)?;
    fields
        .iter()
        .next()
        .and_then(|(key, value)| Some((key.as_str()?, value)))
}

fn number(value: &Value) -> Option<f32> {
    value
        .as_f64()
        .map(|value| value as f32)
        .filter(|value| value.is_finite())
}

fn midi_number(value: &Value) -> Option<u8> {
    value
        .as_u64()
        .and_then(|value| u8::try_from(value).ok())
        .filter(|value| *value <= HIGHEST)
}

fn pair<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<(T, T)> {
    match value.as_sequence()?.as_slice() {
        [first, second] => Some((read(first)?, read(second)?)),
        _ => None,
    }
}

/// As it could be written on one line.
fn show(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "something that is no plain value".into())
}
