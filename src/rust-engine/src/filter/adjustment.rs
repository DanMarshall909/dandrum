//! What a patch may ask to be adjusted inside a filter: the type of each
//! adjustment, the place it acts at, and the control inputs it adds.

use serde::Deserialize;

use super::{MAX_CUTOFF_HZ, MIN_CUTOFF_HZ};
use crate::kernel::ControlDefault;

/// Most adjustments one filter may carry, which bounds its cost.
pub const MAX_FILTER_ADJUSTMENTS: usize = 8;
/// Added to the name of a `saturate` to name its second input.
pub const BIAS_INPUT_SUFFIX: &str = "_bias";

/// Where in the filter a `saturate` acts.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SaturatePlace {
    Input,
    Feedback,
    /// The input of each of the four stages.
    Stages,
    Output,
}

/// Where in the filter a cut acts.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CutPlace {
    Input,
    Feedback,
    Output,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SaturationShape {
    /// Rounds off gradually and stops at a ceiling.
    #[default]
    Smooth,
    /// Leaves the sound alone up to a ceiling and cuts it off there.
    Hard,
    /// Rounds off early and has no ceiling, as a pair of diodes does.
    Diode,
}

/// One entry of a filter's `adjustments`. Its numbers are the defaults of the
/// control inputs it adds, and each default leaves the sound alone or nearly so.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum FilterAdjustment {
    Saturate {
        name: String,
        at: SaturatePlace,
        #[serde(default)]
        shape: SaturationShape,
        #[serde(default)]
        amount: f64,
        #[serde(default)]
        bias: f64,
    },
    LowCut {
        name: String,
        at: CutPlace,
        #[serde(default = "lowest_cut_hz")]
        frequency: f64,
    },
    HighCut {
        name: String,
        at: CutPlace,
        #[serde(default = "highest_cut_hz")]
        frequency: f64,
    },
    BassCompensation {
        name: String,
        #[serde(default)]
        amount: f64,
    },
}

/// Its numbers are checked to be finite, so they compare with themselves.
impl Eq for FilterAdjustment {}

fn lowest_cut_hz() -> f64 {
    MIN_CUTOFF_HZ
}

fn highest_cut_hz() -> f64 {
    MAX_CUTOFF_HZ
}

impl FilterAdjustment {
    pub fn name(&self) -> &str {
        match self {
            Self::Saturate { name, .. }
            | Self::LowCut { name, .. }
            | Self::HighCut { name, .. }
            | Self::BassCompensation { name, .. } => name,
        }
    }

    /// The control inputs this adds to its filter, in the order its values
    /// reach `FilterAlgorithm::set_adjustment`.
    pub fn inputs(&self) -> Vec<(String, ControlDefault)> {
        let input = |name: &str, default: f64, (min, max): (f64, f64), unit: &str| {
            let range = ControlDefault::new(default).with_min(min).with_max(max);
            (name.to_string(), range.with_unit(unit))
        };
        let normalized = ControlDefault::UNIT_NORMALIZED;
        match self {
            Self::Saturate {
                name, amount, bias, ..
            } => vec![
                input(name, *amount, (0.0, 1.0), normalized),
                input(
                    &format!("{name}{BIAS_INPUT_SUFFIX}"),
                    *bias,
                    (-1.0, 1.0),
                    normalized,
                ),
            ],
            Self::LowCut {
                name, frequency, ..
            }
            | Self::HighCut {
                name, frequency, ..
            } => vec![input(
                name,
                *frequency,
                (MIN_CUTOFF_HZ, MAX_CUTOFF_HZ),
                ControlDefault::UNIT_HZ,
            )],
            Self::BassCompensation { name, amount } => {
                vec![input(name, *amount, (0.0, 1.0), normalized)]
            }
        }
    }

    /// Reads a filter's `adjustments`, or says which entry is wrong and how.
    pub fn parse_list(value: &serde_yaml::Value) -> Result<Vec<Self>, String> {
        let entries = value
            .as_sequence()
            .ok_or("filter adjustments must be a list")?;
        if entries.len() > MAX_FILTER_ADJUSTMENTS {
            return Err(format!(
                "a filter takes at most {MAX_FILTER_ADJUSTMENTS} adjustments, not {}",
                entries.len()
            ));
        }
        let mut adjustments = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let adjustment = serde_yaml::from_value::<Self>(entry.clone())
                .map_err(|error| error.to_string())
                .and_then(|adjustment| adjustment.checked())
                .map_err(|error| format!("filter adjustment {}: {error}", index + 1))?;
            adjustments.push(adjustment);
        }
        Ok(adjustments)
    }

    fn checked(self) -> Result<Self, String> {
        let is_name = |name: &str| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
        };
        if !is_name(self.name()) {
            return Err(format!(
                "name '{}' must be made of letters, digits and underscores",
                self.name()
            ));
        }
        for (input, control) in self.inputs() {
            let (min, max) = (
                control.min().unwrap_or(f64::MIN),
                control.max().unwrap_or(f64::MAX),
            );
            if !(min..=max).contains(&control.default()) {
                return Err(format!(
                    "'{input}' is {}, outside {min} to {max}",
                    control.default()
                ));
            }
        }
        Ok(self)
    }

    /// Why `adjustments` cannot serve a filter that already uses the names in
    /// `taken`.
    pub fn conflict<'a>(
        adjustments: &[Self],
        taken: impl IntoIterator<Item = &'a str>,
    ) -> Option<String> {
        let mut names: std::collections::BTreeSet<String> =
            taken.into_iter().map(str::to_string).collect();
        for (input, _) in adjustments.iter().flat_map(Self::inputs) {
            if names.contains(&input) {
                return Some(format!(
                    "filter adjustment input '{input}' has a name the filter already uses"
                ));
            }
            names.insert(input);
        }
        let compensations = adjustments
            .iter()
            .filter(|adjustment| matches!(adjustment, Self::BassCompensation { .. }));
        (compensations.count() > 1)
            .then(|| "a filter takes one bass_compensation adjustment".to_string())
    }
}

#[cfg(test)]
mod tests;
