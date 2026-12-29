use super::AdjustedMoogLadder;
use crate::filter::tests::settled_oscillation;
use crate::filter::{
    CutPlace, FilterAdjustment, FilterAlgorithm, MoogLadder, SaturatePlace, SaturationShape,
};

const RATE_HZ: f64 = 48_000.0;
/// Quiet enough that nothing saturates.
const QUIET: f64 = 1e-6;
const SATURATE_PLACES: [SaturatePlace; 4] = [
    SaturatePlace::Input,
    SaturatePlace::Feedback,
    SaturatePlace::Stages,
    SaturatePlace::Output,
];
const SHAPES: [SaturationShape; 3] = [
    SaturationShape::Smooth,
    SaturationShape::Hard,
    SaturationShape::Diode,
];

fn saturate(at: SaturatePlace, shape: SaturationShape, amount: f64, bias: f64) -> FilterAdjustment {
    FilterAdjustment::Saturate {
        name: "dirt".to_string(),
        at,
        shape,
        amount,
        bias,
    }
}

fn low_cut(at: CutPlace, frequency: f64) -> FilterAdjustment {
    FilterAdjustment::LowCut {
        name: "low".to_string(),
        at,
        frequency,
    }
}

fn high_cut(at: CutPlace, frequency: f64) -> FilterAdjustment {
    FilterAdjustment::HighCut {
        name: "high".to_string(),
        at,
        frequency,
    }
}

fn bass_compensation(amount: f64) -> FilterAdjustment {
    FilterAdjustment::BassCompensation {
        name: "weight".to_string(),
        amount,
    }
}

fn filter(cutoff_hz: f64, resonance: f64, adjustments: &[FilterAdjustment]) -> AdjustedMoogLadder {
    let mut filter = AdjustedMoogLadder::new(RATE_HZ, adjustments);
    filter.set_cutoff(cutoff_hz, RATE_HZ);
    filter.set_resonance(resonance);
    filter
}

fn settled(filter: &mut impl FilterAlgorithm, input: f32) -> f64 {
    f64::from((0..48_000).fold(0.0, |_, _| filter.process(input)))
}

/// Cheap repeatable noise from -1 to 1.
fn noise(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f64 / (1_u64 << 23) as f64 - 1.0
}

#[test]
fn neutral_adjustments_leave_the_ladder_as_it_is() {
    let mut neutral: Vec<FilterAdjustment> = SATURATE_PLACES
        .into_iter()
        .map(|at| saturate(at, SaturationShape::Smooth, 0.0, 1.0))
        .collect();
    neutral.push(bass_compensation(0.0));
    for adjustments in [&[] as &[_], &neutral] {
        let mut adjusted = filter(1_500.0, 0.9, adjustments);
        let mut plain = MoogLadder::new(RATE_HZ);
        plain.set_cutoff(1_500.0);
        plain.set_resonance(0.9);
        let mut state = 7;
        for frame in 0..20_000 {
            let input = noise(&mut state) as f32;
            let (adjusted, plain) = (adjusted.process(input), plain.process(input));
            assert!(
                (adjusted - plain).abs() < 1e-5,
                "because an amount of 0 is no adjustment: {adjusted} and {plain} at frame {frame}"
            );
        }
    }
}

/// Feedback of `k` leaves `1 / (1 + k)` of a constant, and compensation of `c`
/// raises that to `(1 + c * k) / (1 + k)`.
#[test]
fn bass_compensation_gives_back_the_bass_that_resonance_takes() {
    for (resonance, amount, expected_db) in [
        (0.0, 1.0, 0.0),
        (0.5, 1.0, 0.0),
        (0.9, 0.0, -13.59),
        (0.9, 0.5, -4.37),
        (0.9, 1.0, 0.0),
    ] {
        let mut filter = filter(2_000.0, resonance, &[bass_compensation(amount)]);
        let level = 20.0 * (settled(&mut filter, QUIET as f32) / QUIET).log10();
        assert!(
            (level - expected_db).abs() < 0.05,
            "because compensation returns its share of the bass: resonance {resonance}, amount \
             {amount} gave {level:.2} dB, expected {expected_db}"
        );
    }
}

/// `amount` drives the shape by `17 ^ amount - 1` and `bias` moves its middle.
/// A full-scale input keeps its level, and silence stays silent.
#[test]
fn saturation_bends_the_input_and_the_output_along_its_shape() {
    use SaturationShape::{Diode, Hard, Smooth};
    const SATURATED_CONSTANTS: [(SaturationShape, f64, f64, f32, f64, f64); 12] = [
        (Smooth, 0.5, 0.0, 0.1, 0.302766, 0.294706),
        (Smooth, 1.0, 0.0, -0.3, -0.999821, -0.761537),
        (Smooth, 0.5, 0.25, 0.5, 0.198009, 0.198301),
        (Smooth, 0.5, 0.25, -0.5, -0.754292, -0.663498),
        (Hard, 0.5, 0.0, 0.1, 0.311274, 0.302538),
        (Hard, 1.0, 0.0, -0.3, -1.000000, -0.761594),
        (Hard, 0.5, 0.25, 0.5, 0.123106, 0.122487),
        (Hard, 0.5, 0.25, -0.5, -0.810456, -0.704860),
        (Diode, 0.5, 0.0, 0.1, 0.165056, 0.164092),
        (Diode, 1.0, 0.0, -0.3, -0.647210, -0.575363),
        (Diode, 0.5, 0.25, 0.5, 0.356662, 0.360326),
        (Diode, 0.5, 0.25, -0.5, -0.581109, -0.553032),
    ];

    for (shape, amount, bias, input, at_output, at_input) in SATURATED_CONSTANTS {
        for (at, expected) in [
            (SaturatePlace::Output, at_output),
            (SaturatePlace::Input, at_input),
        ] {
            let mut filter = filter(2_000.0, 0.0, &[saturate(at, shape, amount, bias)]);
            assert_eq!(filter.process(0.0), 0.0, "because bias must not leak out");
            let output = settled(&mut filter, input);
            assert!(
                (output - expected).abs() < 1e-5,
                "because {input} bends along {shape:?} at {at:?}, amount {amount}, bias {bias}: \
                 got {output}, expected {expected}"
            );
        }
    }
}

/// Inside the loop a saturation passes quiet sounds unchanged, so it cannot
/// move the resonance they hear. Loud resonance is what it holds down.
#[test]
fn saturation_inside_the_loop_tames_only_loud_resonance() {
    let ring = |adjustments: &[FilterAdjustment], level: f32| {
        let mut filter = filter(1_000.0, 0.9, adjustments);
        (0..9_600)
            .map(|frame| {
                filter
                    .process(level * (std::f64::consts::TAU * f64::from(frame) / 48.0).sin() as f32)
            })
            .skip(4_800)
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    };
    for at in [SaturatePlace::Feedback, SaturatePlace::Stages] {
        for shape in SHAPES {
            let adjustment = [saturate(at, shape, 0.7, 0.0)];
            let quiet = ring(&adjustment, QUIET as f32) / ring(&[], QUIET as f32);
            assert!(
                (quiet - 1.0).abs() < 1e-3,
                "because a quiet sound is not saturated: {shape:?} at {at:?} scaled it by {quiet}"
            );
            let loud = ring(&adjustment, 1.0) / ring(&[], 1.0);
            assert!(
                (loud - 1.0).abs() > 0.02,
                "because a loud sound is: {shape:?} at {at:?} scaled it by {loud}"
            );
        }
    }
}

/// Silence then rests on a flatter part of the shape: each stage passes
/// `1 - tanh(drive * bias) ^ 2` of a quiet sound.
#[test]
fn bias_in_the_stages_lowers_a_quiet_sound() {
    for (bias, expected_db) in [(0.0, 0.0), (0.1, -3.34), (0.3, -26.86)] {
        let adjustment = saturate(SaturatePlace::Stages, SaturationShape::Smooth, 0.5, bias);
        let level = settled(&mut filter(2_000.0, 0.0, &[adjustment]), QUIET as f32) / QUIET;
        assert!(
            (20.0 * level.log10() - expected_db).abs() < 0.05,
            "because bias {bias} lowers a quiet sound: got {:.2} dB, expected {expected_db}",
            20.0 * level.log10()
        );
    }
}

/// The feedback then returns less of a quiet sound, and so takes less of it.
#[test]
fn bias_in_the_feedback_weakens_resonance() {
    for (bias, expected_db) in [(0.0, -13.59), (0.3, -8.77), (1.0, -0.25)] {
        let adjustment = saturate(SaturatePlace::Feedback, SaturationShape::Smooth, 0.5, bias);
        let level = settled(&mut filter(2_000.0, 0.9, &[adjustment]), QUIET as f32) / QUIET;
        assert!(
            (20.0 * level.log10() - expected_db).abs() < 0.05,
            "because bias {bias} weakens the feedback: got {:.2} dB, expected {expected_db}",
            20.0 * level.log10()
        );
    }
}

#[derive(Clone, Copy)]
struct Complex(f64, f64);

impl Complex {
    fn times(self, other: Self) -> Self {
        Self(
            self.0 * other.0 - self.1 * other.1,
            self.0 * other.1 + self.1 * other.0,
        )
    }

    fn over(self, other: Self) -> Self {
        let scale = other.0 * other.0 + other.1 * other.1;
        let Self(re, im) = self.times(Self(other.0, -other.1));
        Self(re / scale, im / scale)
    }
}

/// One pole at `cut_hz` heard at `hz`, as the bilinear transform bends both.
fn low_pass(hz: f64, cut_hz: f64) -> Complex {
    let warp = |hz: f64| (std::f64::consts::PI * hz / RATE_HZ).tan();
    Complex(1.0, 0.0).over(Complex(1.0, warp(hz) / warp(cut_hz)))
}

fn high_pass(hz: f64, cut_hz: f64) -> Complex {
    let Complex(re, im) = low_pass(hz, cut_hz);
    Complex(1.0 - re, -im)
}

fn measured_db(filter: &mut AdjustedMoogLadder, hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for frame in 0..1 << 16 {
        let input = if frame == 0 { QUIET as f32 } else { 0.0 };
        let output = f64::from(filter.process(input)) / QUIET;
        let phase = std::f64::consts::TAU * hz / RATE_HZ * f64::from(frame);
        re += output * phase.cos();
        im -= output * phase.sin();
    }
    20.0 * re.hypot(im).log10()
}

/// `L / (1 + k * C * L)` for a ladder `L` with a cut `C` in its feedback.
#[test]
fn cuts_have_their_exact_response_at_every_place() {
    const CUTOFF_HZ: f64 = 1_000.0;
    // Low enough that no cut in the feedback starts an oscillation.
    const RESONANCE: f64 = 0.5;
    const FEEDBACK: f64 = 0.5 * 4.2;
    type MakeCut = fn(CutPlace, f64) -> FilterAdjustment;
    type Response = fn(f64, f64) -> Complex;
    let cuts: [(MakeCut, Response, f64); 2] =
        [(low_cut, high_pass, 300.0), (high_cut, low_pass, 3_000.0)];
    for (adjustment, response, cut_hz) in cuts {
        for at in [CutPlace::Input, CutPlace::Feedback, CutPlace::Output] {
            for hz in [50.0, 300.0, 1_000.0, 3_000.0] {
                let pole = low_pass(hz, CUTOFF_HZ);
                let ladder = pole.times(pole).times(pole.times(pole));
                let cut = response(hz, cut_hz);
                let (looped, outside) = match at {
                    CutPlace::Feedback => (ladder.times(cut), Complex(1.0, 0.0)),
                    CutPlace::Input | CutPlace::Output => (ladder, cut),
                };
                let loop_gain = Complex(1.0 + FEEDBACK * looped.0, FEEDBACK * looped.1);
                let Complex(re, im) = ladder.over(loop_gain).times(outside);
                let expected = 20.0 * re.hypot(im).log10();
                let level = measured_db(
                    &mut filter(CUTOFF_HZ, RESONANCE, &[adjustment(at, cut_hz)]),
                    hz,
                );
                assert!(
                    (level - expected).abs() < 0.05,
                    "because a cut is one pole wherever it acts: {:?} at {hz} Hz gave {level:.2} \
                     dB, expected {expected:.2}",
                    adjustment(at, cut_hz)
                );
            }
        }
    }
}

/// A cut in the feedback also turns the phase of the loop, which moves the note
/// the filter plays and the resonance it takes. For equal poles at 1 kHz the
/// loop turns half a cycle at 727 Hz, where five of them pass `cos(36 deg) ^ 5`.
#[test]
fn a_cut_in_the_feedback_moves_the_oscillation() {
    let ring = |resonance: f64, adjustment: FilterAdjustment| {
        let mut filter = filter(1_000.0, resonance, &[adjustment]);
        let rendered: Vec<f32> = (0..96_000)
            .map(|frame| filter.process(if frame == 0 { 1.0 } else { 0.0 }))
            .collect();
        settled_oscillation(&rendered, RATE_HZ)
    };
    let (hz, peak) = ring(0.75, high_cut(CutPlace::Feedback, 1_000.0));
    assert!(
        (hz - 727.0).abs() < 2.0 && peak > 0.05,
        "because a high cut starts a lower note at a lower resonance: {hz} Hz, peak {peak}"
    );
    let (_, peak) = ring(0.65, high_cut(CutPlace::Feedback, 1_000.0));
    assert!(peak < 1e-6, "because 0.69 is where it starts: peak {peak}");
    let (_, peak) = ring(1.0, low_cut(CutPlace::Feedback, 200.0));
    assert!(
        peak < 1e-6,
        "because this low cut keeps the loop below oscillation: peak {peak}"
    );
}

/// The same ladder written as plainly as possible and solved by halving.
struct Reference {
    /// The amount of smooth saturation in the stages and, with `BIAS`, in the
    /// feedback.
    squash: f64,
    /// The saturated input and the output of each stage, one sample ago.
    stages: [(f64, f64); 4],
    /// The input and output of the low pass inside the feedback's low cut.
    cut: (f64, f64),
    warped: f64,
    cut_warped: f64,
    feedback: f64,
}

impl Reference {
    const BIAS: f64 = 0.1;

    fn bend(&self, sample: f64, bias: f64) -> f64 {
        let drive = 17.0_f64.powf(self.squash) - 1.0;
        if drive == 0.0 {
            return sample;
        }
        ((drive * (sample + bias)).tanh() - (drive * bias).tanh()) / drive
    }

    fn pole(warped: f64, input: f64, (last_input, last_output): (f64, f64)) -> f64 {
        (warped * (input + last_input) + (1.0 - warped) * last_output) / (1.0 + warped)
    }

    fn advance(&self, drive: f64) -> ([(f64, f64); 4], (f64, f64), f64) {
        let mut stages = self.stages;
        let mut sample = drive.tanh();
        for stage in &mut stages {
            let input = self.bend(sample, 0.0);
            sample = Self::pole(self.warped, input, *stage);
            *stage = (input, sample);
        }
        let bent = self.bend(sample, Self::BIAS);
        let low = Self::pole(self.cut_warped, bent, self.cut);
        (stages, (bent, low), bent - low)
    }

    fn process(&mut self, input: f64) -> f64 {
        let (mut low, mut high) = (-1e4, 1e4);
        for _ in 0..80 {
            let drive = (low + high) / 2.0;
            if drive + self.feedback * self.advance(drive).2 < input {
                low = drive;
            } else {
                high = drive;
            }
        }
        (self.stages, self.cut, _) = self.advance((low + high) / 2.0);
        self.stages[3].1
    }
}

/// How far the filter strays from the reference on a saw at 110 Hz.
fn worst_error(
    (rate_hz, cutoff_hz, resonance): (f64, f64, f64),
    (squash, cut_hz, compensation): (f64, f64, f64),
    level: f64,
) -> f64 {
    let warp = |hz: f64| (std::f64::consts::PI * (hz / rate_hz).min(0.49)).tan();
    let smooth = SaturationShape::Smooth;
    let mut filter = AdjustedMoogLadder::new(
        rate_hz,
        &[
            saturate(SaturatePlace::Stages, smooth, squash, 0.0),
            saturate(SaturatePlace::Feedback, smooth, squash, Reference::BIAS),
            low_cut(CutPlace::Feedback, cut_hz),
            bass_compensation(compensation),
        ],
    );
    filter.set_cutoff(cutoff_hz, rate_hz);
    filter.set_resonance(resonance);
    let feedback = resonance * 4.2;
    let mut reference = Reference {
        squash,
        stages: [(0.0, 0.0); 4],
        cut: (0.0, 0.0),
        warped: warp(cutoff_hz),
        cut_warped: warp(cut_hz),
        feedback,
    };
    (0..9_600).fold(0.0, |worst, frame| {
        let phase = (f64::from(frame) * 110.0 / rate_hz).fract();
        let input = (level * (2.0 * phase - 1.0)) as f32;
        let output = f64::from(filter.process(input));
        let expected = reference.process(f64::from(input) * (1.0 + compensation * feedback));
        f64::max(worst, (output - expected).abs())
    })
}

/// The low rates put the cutoff at its limit, where the loop is hardest to
/// solve.
#[test]
fn the_feedback_is_solved_within_the_sample_through_every_adjustment() {
    for (rate_hz, cutoff_hz, resonance) in [
        (48_000.0, 300.0, 0.9),
        (48_000.0, 3_000.0, 0.9),
        (48_000.0, 16_000.0, 0.9),
        (22_050.0, 12_000.0, 1.0),
        (32_000.0, 16_000.0, 1.0),
    ] {
        for settings in [
            (0.5, 200.0, 0.0),
            (0.0, 120.0, 0.0),
            (0.0, 20.0, 0.7),
            (0.3, 20.0, 1.0),
        ] {
            for level in [0.5, 1.0, 4.0] {
                let error = worst_error((rate_hz, cutoff_hz, resonance), settings, level);
                assert!(
                    error < 1e-3,
                    "because every place in the loop is solved together: {cutoff_hz} Hz at \
                     {rate_hz} Hz, (squash, cut, compensation) {settings:?}, level {level} was \
                     {error} off"
                );
            }
        }
    }
}

/// The cost of a sample is its number of steps, so hot sounds must not need
/// many more than quiet ones.
#[test]
fn a_hot_sound_is_solved_in_few_steps() {
    for rate_hz in [22_050.0, 48_000.0] {
        for at in [SaturatePlace::Feedback, SaturatePlace::Stages] {
            for shape in SHAPES {
                for (amount, bias) in [(0.5, 0.0), (1.0, 0.0), (0.6, 0.3)] {
                    let adjustments = [saturate(at, shape, amount, bias), bass_compensation(1.0)];
                    let mut filter = AdjustedMoogLadder::new(rate_hz, &adjustments);
                    filter.set_cutoff(2_000.0, rate_hz);
                    filter.set_resonance(0.9);
                    for frame in 0..9_600 {
                        let phase = (f64::from(frame) * 110.0 / rate_hz).fract();
                        filter.process((8.0 * phase - 4.0) as f32);
                    }
                    assert!(
                        filter.most_steps <= 14,
                        "because each step costs as much as a plain sample: {shape:?} at {at:?}, \
                         amount {amount}, bias {bias} at {rate_hz} Hz took {}",
                        filter.most_steps
                    );
                }
            }
        }
    }
}

#[test]
fn adjusted_filters_stay_bounded_and_silent_from_reset() {
    for shape in SHAPES {
        let adjustments = [
            bass_compensation(0.5),
            saturate(SaturatePlace::Input, shape, 0.5, 0.0),
            saturate(SaturatePlace::Feedback, shape, 0.5, 0.0),
            saturate(SaturatePlace::Stages, shape, 0.5, 0.0),
            low_cut(CutPlace::Feedback, 100.0),
            high_cut(CutPlace::Feedback, 5_000.0),
        ];
        let ranges: Vec<_> = adjustments
            .iter()
            .flat_map(FilterAdjustment::inputs)
            .map(|(_, control)| (control.min().unwrap(), control.max().unwrap()))
            .collect();
        let mut filter = filter(1_000.0, 0.5, &adjustments);
        let mut state = 11;
        for frame in 0..100_000 {
            filter.set_cutoff_control((noise(&mut state).abs() * 1.2) as f32, RATE_HZ);
            filter.set_resonance_control(noise(&mut state).abs() as f32);
            for (input, (min, max)) in ranges.iter().enumerate() {
                let value = min + (max - min) * noise(&mut state).abs();
                filter.set_adjustment(input, value as f32);
            }
            let output = filter.process((noise(&mut state) * 4.0) as f32);
            assert!(
                output.abs() < 8.0,
                "because jumping settings must not make the filter run away: {shape:?} gave \
                 {output} at frame {frame}"
            );
        }
        filter.reset();
        assert!(
            (0..1_000).all(|_| filter.process(0.0) == 0.0),
            "because a new note must not hear the last one: {shape:?}"
        );
    }
}

/// Each control input of each adjustment, moved after construction, gives the
/// filter that is built with that value.
#[test]
fn moving_an_adjustment_equals_building_with_it() {
    let hard = SaturationShape::Hard;
    let built = [
        saturate(SaturatePlace::Input, hard, 0.6, 0.2),
        low_cut(CutPlace::Output, 400.0),
        high_cut(CutPlace::Feedback, 2_500.0),
        bass_compensation(0.7),
    ];
    let start = [
        saturate(SaturatePlace::Input, hard, 0.0, 0.0),
        low_cut(CutPlace::Output, 20.0),
        high_cut(CutPlace::Feedback, 20_000.0),
        bass_compensation(0.0),
    ];
    let mut expected = filter(1_000.0, 0.7, &built);
    let mut moved = filter(1_000.0, 0.7, &start);
    for (input, (_, control)) in built.iter().flat_map(FilterAdjustment::inputs).enumerate() {
        moved.set_adjustment(input, control.default() as f32);
        // Held values must not be worked out again.
        moved.set_adjustment(input, control.default() as f32);
    }
    let mut state = 3;
    for frame in 0..4_800 {
        let input = noise(&mut state) as f32;
        let (moved, expected) = (moved.process(input), expected.process(input));
        assert!(
            (moved - expected).abs() < 1e-5,
            "because each input moves its own setting: {moved}, expected {expected} at {frame}"
        );
    }
}
