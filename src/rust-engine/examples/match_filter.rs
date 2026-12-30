//! Fits the Moog filter to a recording of real hardware, to find out which
//! settings and adjustments bring the two together. docs/filter-matching.md
//! explains the method and how to read the scores.
//!
//! ```text
//! match_filter <dry.f32> <wet.f32> <clips> [key=value ...] [adjustments=<file.yaml>] [out=<prefix>]
//! ```
//!
//! Both files hold mono 32-bit floats. A clip is `start+length` in seconds.
//! Each clip gets one resonance and a path of cutoffs, the best that a beam
//! search finds; everything else is stated on the command line.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use dandrum_engine::filter::{AdjustedMoogLadder, FilterAdjustment, FilterAlgorithm, Oversampled};

/// How long one step of the cutoff path lasts.
const STEP_SECONDS: f64 = 0.004;
/// How often the cutoff moves on its way through a step.
const RAMP_SECONDS: f64 = 0.000_36;
/// The start of a clip settles the filter and is not scored.
const WARM_UP_SECONDS: f64 = 0.2;
/// The cutoffs searched, in octaves above 1 Hz: 32 Hz to 20 kHz.
const LOWEST_CUTOFF: f64 = 5.0;
const HIGHEST_CUTOFF: f64 = 14.3;
/// The cutoff changes that each path tries at each step, in octaves.
const MOVES: [f64; 12] = [
    -2.4, -1.1, -0.5, -0.22, -0.09, 0.0, 0.09, 0.22, 0.5, 1.1, 2.4, 4.0,
];
/// Paths closer than this, in octaves, count as the same one.
const DISTINCT: f64 = 0.05;
/// The first scan of the resonance; the best is then narrowed by these steps.
const RESONANCES: [f64; 7] = [0.0, 0.16, 0.32, 0.48, 0.64, 0.8, 0.95];
const RESONANCE_STEPS: [f64; 3] = [0.08, 0.04, 0.02];
/// Undoing the output's low cut stops here, so that it does not pile up drift.
const DRIFT_HZ: f64 = 0.3;
/// Weighs the highs of the error as much as a sound's falling spectrum hides them.
/// It is stated for one rate, so that a score means the same at every rate.
const EMPHASIS: f64 = 0.9;
const EMPHASIS_RATE: f64 = 44_100.0;
/// Samples on each side that a sample between two others is made from.
const SINC_REACH: usize = 32;
const MOST_THREADS: usize = 12;

struct Settings {
    numbers: HashMap<String, f64>,
    adjustments: Vec<FilterAdjustment>,
}

impl Settings {
    /// `key` as given, or what [`main`] lists as its default.
    fn get(&self, key: &str) -> f64 {
        self.numbers[key]
    }
}

struct Clip {
    start: f64,
    length: f64,
}

/// Leaves only the two conversions of an oversampled filter.
struct Nothing;

impl FilterAlgorithm for Nothing {
    fn process(&mut self, input: f32) -> f32 {
        input
    }

    fn reset(&mut self) {}
}

#[derive(Default)]
struct Fit {
    error: f64,
    energy: f64,
    resonance: f64,
    path: Vec<f64>,
    output: Vec<f64>,
}

impl Fit {
    fn decibels(&self) -> f64 {
        10.0 * (self.error / self.energy).log10()
    }
}

/// The filter as the engine builds it, with `oversampling` at 1 or 2.
#[derive(Clone)]
enum Moog {
    Plain(AdjustedMoogLadder),
    Oversampled(Box<Oversampled<AdjustedMoogLadder>>),
}

impl Moog {
    fn new(rate: f64, adjustments: &[FilterAdjustment], oversampled: bool) -> Self {
        if oversampled {
            let factor = f64::from(Oversampled::<AdjustedMoogLadder>::FACTOR);
            let filter = AdjustedMoogLadder::new(rate * factor, adjustments);
            Self::Oversampled(Box::new(Oversampled::new(filter)))
        } else {
            Self::Plain(AdjustedMoogLadder::new(rate, adjustments))
        }
    }

    fn get(&mut self) -> &mut dyn FilterAlgorithm {
        match self {
            Self::Plain(filter) => filter,
            Self::Oversampled(filter) => filter.as_mut(),
        }
    }
}

#[derive(Clone)]
struct Path {
    filter: Moog,
    last_error: f64,
    cutoff: f64,
    cost: f64,
    parent: usize,
}

struct Target<'a> {
    rate: f64,
    step: usize,
    ramp: usize,
    dry: &'a [f64],
    wet: &'a [f64],
    input_gain: f64,
    output_gain: f64,
    /// Discourages moves of the cutoff that hardly improve the match.
    penalty: f64,
    paths: usize,
    oversampled: bool,
    emphasis: f64,
}

fn emphasized_energy(samples: &[f64], emphasis: f64) -> f64 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - emphasis * pair[0]).powi(2))
        .sum()
}

impl Target<'_> {
    /// Moves `path` to `cutoff` over one step and returns the error it made.
    fn advance(
        &self,
        path: &mut Path,
        start: usize,
        cutoff: f64,
        mut output: Option<&mut Vec<f64>>,
    ) -> f64 {
        let from = path.cutoff;
        let mut total = 0.0;
        for frame in 0..self.step {
            if frame % self.ramp == 0 {
                let done = ((frame + self.ramp) as f64 / self.step as f64).min(1.0);
                let octaves = from + (cutoff - from) * done;
                path.filter.get().set_cutoff(octaves.exp2(), self.rate);
            }
            let Some(dry) = self.dry.get(start + frame) else {
                break;
            };
            let sample = f64::from(path.filter.get().process((dry * self.input_gain) as f32))
                * self.output_gain
                / self.input_gain;
            let error = sample - self.wet[start + frame];
            total += (error - self.emphasis * path.last_error).powi(2);
            path.last_error = error;
            if let Some(output) = output.as_deref_mut() {
                output.push(sample);
            }
        }
        path.cutoff = cutoff;
        total
    }

    /// The cost of a move, with the step after it as lookahead.
    fn cost(&self, path: &Path, start: usize, cutoff: f64, penalty: f64) -> f64 {
        let mut trial = path.clone();
        let moved = cutoff - path.cutoff;
        path.cost
            + self.advance(&mut trial, start, cutoff, None)
            + self.advance(&mut trial, start + self.step, cutoff, None)
            + penalty * moved * moved
    }

    fn penalty_at(&self, start: usize) -> f64 {
        let end = (start + 2 * self.step).min(self.wet.len());
        self.penalty * emphasized_energy(&self.wet[start..end], self.emphasis) + 1e-7
    }

    fn narrow(&self, path: &Path, start: usize, mut best: (f64, f64), penalty: f64) -> f64 {
        let mut reach = (0.4 * (best.1 - path.cutoff).abs()).max(0.045);
        for _ in 0..4 {
            for cutoff in [best.1 - reach, best.1 + reach] {
                if (LOWEST_CUTOFF..=HIGHEST_CUTOFF).contains(&cutoff) {
                    let cost = self.cost(path, start, cutoff, penalty);
                    if cost < best.0 {
                        best = (cost, cutoff);
                    }
                }
            }
            reach /= 2.0;
        }
        best.1
    }

    /// The best cutoff path at a held resonance.
    fn search(&self, adjustments: &[FilterAdjustment], resonance: f64) -> Fit {
        let new_path = |cutoff: f64| {
            let mut filter = Moog::new(self.rate, adjustments, self.oversampled);
            filter.get().set_resonance(resonance);
            Path {
                filter,
                last_error: 0.0,
                cutoff,
                cost: 0.0,
                parent: 0,
            }
        };
        let mut paths: Vec<Path> = (0..17)
            .map(|i| new_path(5.6 + 0.5 * f64::from(i)))
            .collect();
        let mut history: Vec<Vec<(f64, usize)>> = vec![];
        for start in (0..self.dry.len()).step_by(self.step) {
            let penalty = self.penalty_at(start);
            let mut trials: Vec<(f64, usize, f64)> = vec![];
            for (index, path) in paths.iter().enumerate() {
                for cutoff in MOVES.map(|octaves| path.cutoff + octaves) {
                    if (LOWEST_CUTOFF..=HIGHEST_CUTOFF).contains(&cutoff) {
                        trials.push((self.cost(path, start, cutoff, penalty), index, cutoff));
                    }
                }
            }
            trials.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut kept: Vec<(f64, usize, f64)> = vec![];
            for trial in trials {
                if kept
                    .iter()
                    .all(|other| (other.2 - trial.2).abs() > DISTINCT)
                {
                    kept.push(trial);
                }
                if kept.len() == self.paths {
                    break;
                }
            }
            paths = kept
                .into_iter()
                .map(|(cost, parent, cutoff)| {
                    let mut path = paths[parent].clone();
                    let cutoff = self.narrow(&path, start, (cost, cutoff), penalty);
                    let moved = cutoff - path.cutoff;
                    path.cost +=
                        self.advance(&mut path, start, cutoff, None) + penalty * moved * moved;
                    path.parent = parent;
                    path
                })
                .collect();
            history.push(
                paths
                    .iter()
                    .map(|path| (path.cutoff, path.parent))
                    .collect(),
            );
        }
        let mut at = (0..paths.len())
            .min_by(|a, b| paths[*a].cost.total_cmp(&paths[*b].cost))
            .expect("a search keeps at least one path");
        let mut cutoffs: Vec<f64> = history
            .iter()
            .rev()
            .map(|step| {
                let (cutoff, parent) = step[at];
                at = parent;
                cutoff
            })
            .collect();
        cutoffs.reverse();
        self.replay(new_path(cutoffs[0]), resonance, cutoffs)
    }

    fn replay(&self, mut path: Path, resonance: f64, cutoffs: Vec<f64>) -> Fit {
        let warm_up = (WARM_UP_SECONDS * self.rate) as usize;
        let mut fit = Fit {
            resonance,
            energy: emphasized_energy(&self.wet[warm_up..], self.emphasis),
            ..Fit::default()
        };
        for (index, cutoff) in cutoffs.iter().enumerate() {
            let start = index * self.step;
            let error = self.advance(&mut path, start, *cutoff, Some(&mut fit.output));
            if start >= warm_up {
                fit.error += error;
            }
        }
        fit.path = cutoffs.iter().map(|octaves| octaves.exp2()).collect();
        fit
    }
}

/// The dry line at `position`, in samples. It repeats every `period` samples
/// from `first` on, so that a silent start is played once.
fn dry_at(dry: &[f64], position: f64, first: f64, period: f64) -> f64 {
    if position < 0.0 {
        return 0.0;
    }
    let position = if position < first {
        position
    } else {
        first + (position - first) % period
    };
    // A windowed sinc: a rougher interpolation would dull the highs, and the
    // filter would be blamed for it.
    let nearest = position.floor() as usize;
    (nearest.saturating_sub(SINC_REACH - 1)..=nearest + SINC_REACH)
        .map(|index| {
            let distance = position - index as f64;
            let window = (PI * distance / (2.0 * SINC_REACH as f64)).cos().powi(2);
            let sinc = if distance == 0.0 {
                1.0
            } else {
                (PI * distance).sin() / (PI * distance)
            };
            dry.get(index).copied().unwrap_or(0.0) * sinc * window
        })
        .sum()
}

/// `(s + zero) / (s + pole)`: a low cut at `pole` if `zero` is 0, and what
/// undoes a low cut at `zero` if `pole` is near 0.
fn shelf(samples: &[f64], zero_hz: f64, pole_hz: f64, rate: f64) -> Vec<f64> {
    let (zero, pole) = (PI * zero_hz / rate, PI * pole_hz / rate);
    let (mut input, mut output) = (0.0, 0.0);
    samples
        .iter()
        .map(|&sample| {
            output = ((1.0 + zero) * sample - (1.0 - zero) * input + (1.0 - pole) * output)
                / (1.0 + pole);
            input = sample;
            output
        })
        .collect()
}

/// `dry` and `wet` are lined up.
fn fit(dry: &[f64], wet: &[f64], clip: &Clip, settings: &Settings) -> Fit {
    let rate = settings.get("rate");
    let start = (clip.start * rate) as usize;
    let end = (start + ((clip.length + WARM_UP_SECONDS) * rate) as usize).min(wet.len());
    let gain = |key: &str| 10.0_f64.powf(settings.get(key) / 20.0);
    let ramp = ((RAMP_SECONDS * rate) as usize).max(1);
    let target = Target {
        rate,
        step: ((STEP_SECONDS * rate) as usize).next_multiple_of(ramp),
        ramp,
        dry: &dry[start..end],
        wet: &wet[start..end],
        input_gain: gain("input_db"),
        output_gain: gain("output_db"),
        penalty: settings.get("penalty"),
        paths: settings.get("paths") as usize,
        oversampled: settings.get("oversampling") > 1.0,
        emphasis: EMPHASIS.powf(EMPHASIS_RATE / rate),
    };
    let search = |resonance: f64| target.search(&settings.adjustments, resonance);
    let mut best = RESONANCES
        .into_iter()
        .map(search)
        .min_by(|a, b| a.error.total_cmp(&b.error))
        .expect("the scan is not empty");
    for step in RESONANCE_STEPS {
        for resonance in [best.resonance - step, best.resonance + step] {
            if (0.0..=1.0).contains(&resonance) {
                let trial = search(resonance);
                if trial.error < best.error {
                    best = trial;
                }
            }
        }
    }
    best
}

fn fit_all(dry: &[f64], wet: &[f64], clips: &[Clip], settings: &Settings) -> Vec<Fit> {
    let next = AtomicUsize::new(0);
    let fits = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..clips.len().min(MOST_THREADS) {
            scope.spawn(|| {
                while let Some((index, clip)) = {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    clips.get(index).map(|clip| (index, clip))
                } {
                    let fit = fit(dry, wet, clip, settings);
                    fits.lock().expect("no fit panicked").push((index, fit));
                }
            });
        }
    });
    let mut fits = fits.into_inner().expect("no fit panicked");
    fits.sort_by_key(|(index, _)| *index);
    fits.into_iter().map(|(_, fit)| fit).collect()
}

type Failure = Box<dyn std::error::Error>;

fn read(path: &str) -> Result<Vec<f64>, Failure> {
    Ok(std::fs::read(path)?
        .chunks_exact(4)
        .map(|bytes| f64::from(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])))
        .collect())
}

fn write(path: String, samples: &[f64]) -> std::io::Result<()> {
    let bytes: Vec<u8> = samples
        .iter()
        .flat_map(|sample| (*sample as f32).to_le_bytes())
        .collect();
    std::fs::write(path, bytes)
}

fn main() -> Result<(), Failure> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [dry, wet, clips, options @ ..] = arguments.as_slice() else {
        return Err(
            "usage: match_filter <dry.f32> <wet.f32> <start+length,...> [key=value ...]".into(),
        );
    };
    let mut settings = Settings {
        numbers: [
            ("rate", 44_100.0),
            // Seconds from the dry line to the wet one.
            ("delay", 0.0),
            // The dry line repeats every so many seconds, from this second on.
            ("repeats", 1e9),
            ("repeats_from", 0.0),
            // -1 if the wet recording is upside down.
            ("polarity", 1.0),
            ("input_db", 0.0),
            ("output_db", 0.0),
            // Low cuts of the equipment around the filter, in Hz.
            ("cut_in", 0.0),
            ("cut_out", 0.0),
            ("oversampling", 1.0),
            ("penalty", 0.002),
            ("paths", 5.0),
        ]
        .map(|(key, value)| (key.to_string(), value))
        .into(),
        adjustments: vec![],
    };
    let mut prefix = None;
    for option in options {
        let (key, value) = option.split_once('=').ok_or("an option is key=value")?;
        match key {
            "adjustments" => {
                let list = serde_yaml::from_str(&std::fs::read_to_string(value)?)?;
                settings.adjustments = FilterAdjustment::parse_list(&list)?;
            }
            "out" => prefix = Some(value),
            _ => {
                *settings
                    .numbers
                    .get_mut(key)
                    .ok_or(format!("no option {key}"))? = value.parse()?
            }
        }
    }
    let clips = clips
        .split(',')
        .map(|clip| {
            let (start, length) = clip.split_once('+').ok_or("a clip is start+length")?;
            Ok(Clip {
                start: start.parse()?,
                length: length.parse()?,
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;

    let rate = settings.get("rate");
    let mut wet = read(wet)?;
    for sample in &mut wet {
        *sample *= settings.get("polarity");
    }
    let dry = read(dry)?;
    let [delay, first, period] =
        ["delay", "repeats_from", "repeats"].map(|key| settings.get(key) * rate);
    let mut dry: Vec<f64> = (0..wet.len())
        .map(|frame| dry_at(&dry, frame as f64 - delay, first, period))
        .collect();
    if settings.get("cut_in") > 0.0 {
        dry = shelf(&dry, 0.0, settings.get("cut_in"), rate);
    }
    if settings.get("oversampling") > 1.0 {
        // The conversions delay the highs a little more than the lows, which is
        // not heard but would count as an error. Give the recording the same.
        let mut conversions = Oversampled::new(Nothing);
        for sample in &mut wet {
            *sample = f64::from(conversions.process(*sample as f32));
        }
    }
    if settings.get("cut_out") > 0.0 {
        wet = shelf(&wet, settings.get("cut_out"), DRIFT_HZ, rate);
    }

    let fits = fit_all(&dry, &wet, &clips, &settings);
    for (clip, fit) in clips.iter().zip(&fits) {
        println!(
            "{:6.2} s  {:6.1} dB  resonance {:.2}",
            clip.start,
            fit.decibels(),
            fit.resonance
        );
        if let Some(prefix) = prefix {
            write(format!("{prefix}-{:.2}.f32", clip.start), &fit.output)?;
            write(format!("{prefix}-{:.2}-cutoff.f32", clip.start), &fit.path)?;
        }
    }
    let mean = fits.iter().map(Fit::decibels).sum::<f64>() / fits.len() as f64;
    println!("mean      {mean:6.2} dB");
    Ok(())
}
