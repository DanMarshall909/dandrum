//! Kernel builtin registry: the authoritative kernel-model declaration of every
//! Rust primitive (see `unify-graph-kernel` §2.4, §3.1).
//!
//! Each builtin is a [`GraphDefinition`] with an empty body — a primitive
//! implemented in Rust rather than authored in YAML — declaring its **ports**
//! (name, direction, signal type, channel count), the **control defaults** of
//! its tunable inputs, its construction-time **static parameters**, and its true
//! processing **latency**.
//!
//! Latencies are the actual per-node values, verified against the DSP: spectral
//! analysis/synthesis has `fft_size - 1` samples (see `crate::spectral`), and
//! uniformly-partitioned overlap-add convolution has one partition block
//! (`crate::convolution::Convolution::BLOCK_SIZE`). Every other builtin declares
//! [`LatencySpec::Zero`] explicitly, so the audit is exhaustive rather than
//! implicit.
//!
//! Channel-independent processors declare a `channels` static parameter and use
//! it for their signal-path ports. Echo and reverb use the same span model but
//! constrain the resolved width to their supported mono/stereo DSP shapes.
//!
//! Numeric tunable parameters are declared here as control input ports carrying
//! their default and range. Non-resource text/enum/integer construction-time
//! parameters are static parameters. Resource conversion remains in §3.5.

use crate::builtins::module_types as names;
use crate::builtins::{
    CURVE_EXPONENTIAL, CURVE_HARD_CLIP, CURVE_LINEAR, CURVE_LOGARITHMIC, CURVE_PARAMETER,
    CURVE_S_CURVE, CURVE_SOFT_CLIP, CURVE_STEP, DELAY_SAMPLES_PARAMETER, DETECTION_MODE_PARAMETER,
    DETECTION_MODE_PEAK, DETECTION_MODE_RMS, DRIFT_DEFAULT_SEED, DRIFT_SEED_PARAMETER,
    DYNAMICS_DETECTION_PARAMETER, DYNAMICS_MODE_LEVEL, DYNAMICS_MODE_PARAMETER,
    DYNAMICS_MODE_TRANSIENT, DYNAMICS_TOPOLOGY_FEEDBACK, DYNAMICS_TOPOLOGY_FEEDFORWARD,
    DYNAMICS_TOPOLOGY_PARAMETER, EVENT_FILTER_NOTE_PARAMETER, EVENT_FILTER_NOTE_SELECTOR,
    EVENT_FILTER_SELECTOR_DEFAULT, EVENT_FILTER_SELECTOR_PARAMETER, FILTER_ADJUSTMENTS_PARAMETER,
    FILTER_ALGORITHM_BIQUAD, FILTER_ALGORITHM_COMB, FILTER_ALGORITHM_DIODE_LADDER,
    FILTER_ALGORITHM_MOOG, FILTER_ALGORITHM_PARAMETER, FILTER_COMB_TYPE_PARAMETER,
    FILTER_MODE_HIGHPASS, FILTER_MODE_LOWPASS, FILTER_MODE_PARAMETER, FILTER_MODE_PEAKING,
    FILTER_OVERSAMPLING_OFF, FILTER_OVERSAMPLING_PARAMETER, INTERPOLATION_CUBIC,
    INTERPOLATION_LINEAR, INTERPOLATION_PARAMETER, NOISE_DEFAULT_SEED, NOISE_SEED_PARAMETER,
    PHASE_MODE_FREE, PHASE_MODE_PARAMETER, PHASE_MODE_RETRIGGER, SCRIPT_LANGUAGE_PARAMETER,
    SCRIPT_LANGUAGE_RHAI, SCRIPT_SOURCE_PARAMETER, SPECTRAL_DEFAULT_FFT_SIZE,
    SPECTRAL_FFT_SIZE_PARAMETER, SPECTRAL_MODE_GATE, SPECTRAL_MODE_PARAMETER,
    SPECTRAL_MODE_PASSTHROUGH, SPECTRAL_WINDOW_HANN, SPECTRAL_WINDOW_PARAMETER, STEPS_PARAMETER,
    WAVEFORM_CLEAN_SAW, WAVEFORM_PARAMETER, WAVEFORM_SAW, WAVEFORM_SINE, WAVEFORM_SQUARE,
    WAVEFORM_TRANSISTOR_SQUARE, WAVEFORM_TRIANGLE,
};
use crate::convolution::Convolution;
use crate::graph::SignalType;
use crate::graph::builtin_ports as ports;

use super::capability::ParameterUpdateTiming;
use super::{
    ChannelCount, ControlDefault, DefinitionRegistry, GraphDefinition, LatencySpec, Multiplicity,
    POLY_ALLOCATION_OLDEST_STEAL, POLY_ALLOCATION_PARAM, POLY_ALLOCATION_QUIETEST_STEAL,
    POLY_ALLOCATION_REJECT_NEW, POLY_DEFINITION, POLY_MAX_VOICES_PARAM, POLY_NOTE_EVENTS_INPUT,
    POLY_WRAPPED_DEFINITION_PARAM, Port, ResourceKind, StaticParam, StaticType, StaticValue,
    VOICE_GATE_OUTPUT, VOICE_INTRINSIC_DEFINITION, VOICE_NOTE_OUTPUT, VOICE_VELOCITY_OUTPUT,
};

const MONO: u32 = 1;

/// Defaults of the `adsr` inputs. The three times are milliseconds.
pub const ADSR_ATTACK_DEFAULT_MS: f64 = 5.0;
pub const ADSR_DECAY_DEFAULT_MS: f64 = 30.0;
pub const ADSR_SUSTAIN_DEFAULT: f64 = 0.7;
pub const ADSR_RELEASE_DEFAULT_MS: f64 = 200.0;
/// Default of `oscillator.phase`: the start of the waveform.
pub const OSCILLATOR_PHASE_DEFAULT: f64 = 0.0;
/// Default of `filter.cutoff`: 400 Hz on the shared cutoff curve, which is
/// `ln(400 / 20) / ln(20_000 / 20)`.
pub const FILTER_CUTOFF_DEFAULT: f64 = 0.433_676_665;
/// The furthest modulation can take `filter.cutoff`, about 80 kHz. The top of
/// the audible range is 1.0; the room above it lets a filter go on opening at
/// high sample rates.
pub const FILTER_CUTOFF_MAX: f64 = 1.2;
/// Defaults of `filter.resonance`, none, and of `filter.gain`, 0 dB.
pub const FILTER_RESONANCE_DEFAULT: f64 = 0.0;
pub const FILTER_GAIN_DEFAULT: f64 = 0.5;
/// Default of `spectral_processor.threshold`, in decibels relative to full
/// scale (dBFS).
pub const SPECTRAL_DEFAULT_THRESHOLD_DB: f64 = -40.0;
/// Defaults of the normalized `saturator` inputs: no drive, no offset (the
/// middle of the bias range) and the first curve.
pub const SATURATOR_DRIVE_DEFAULT: f64 = 0.0;
pub const SATURATOR_BIAS_DEFAULT: f64 = 0.5;
pub const SATURATOR_CURVE_SELECT_DEFAULT: f64 = 0.0;
/// Declared range of `gain.gain`. A negative gain inverts polarity.
pub const GAIN_MIN: f64 = -4.0;
pub const GAIN_MAX: f64 = 4.0;
/// Default of both `control_multiply` operands: the identity of a product.
pub const CONTROL_MULTIPLY_DEFAULT_OPERAND: f64 = 1.0;
/// What the diode of `accent_sweep` takes off its input.
pub const ACCENT_SWEEP_THRESHOLD_DEFAULT: f64 = 0.1;
/// How many new random values `drift` heads for in a second. 0 holds still.
pub const DRIFT_RATE_DEFAULT_HZ: f64 = 0.3;
pub const DRIFT_RATE_MAX_HZ: f64 = 20.0;
/// Which of its random wanders `drift` follows, rounded to a whole number.
pub const DRIFT_VARIANT_DEFAULT: f64 = 0.0;
pub const DRIFT_VARIANT_MAX: f64 = 65_535.0;
/// Default and declared range of `semitones_to_ratio.semitones`.
pub const SEMITONES_TO_RATIO_DEFAULT: f64 = 0.0;
pub const SEMITONES_TO_RATIO_MIN: f64 = -128.0;
pub const SEMITONES_TO_RATIO_MAX: f64 = 128.0;

/// Static parameter that drives the spectral processor's FFT frame size.
pub const SPECTRAL_FFT_SIZE_PARAM: &str = SPECTRAL_FFT_SIZE_PARAMETER;
pub const DELAY_SAMPLES_PARAM: &str = DELAY_SAMPLES_PARAMETER;
pub const CHANNELS_PARAM: &str = "channels";
pub const SAMPLE_RESOURCE_PARAM: &str = "sample";
pub const IMPULSE_RESPONSE_RESOURCE_PARAM: &str = "impulse_response";
/// Default FFT frame size, matching the legacy spectral builtin.
/// Spectral processing latency is `fft_size - SPECTRAL_LATENCY_OFFSET` samples.
const SPECTRAL_LATENCY_OFFSET: u32 = 1;

fn poly_audio_in(name: &str) -> Port {
    Port::input(name, SignalType::Audio, ChannelCount::param(CHANNELS_PARAM))
}

fn poly_audio_out(name: &str) -> Port {
    Port::output(name, SignalType::Audio, ChannelCount::param(CHANNELS_PARAM))
}

fn control_in(name: &str) -> Port {
    Port::input(name, SignalType::Control, MONO)
}

fn control_out(name: &str) -> Port {
    Port::output(name, SignalType::Control, MONO)
}

fn poly_control_in(name: &str) -> Port {
    Port::input(
        name,
        SignalType::Control,
        ChannelCount::param(CHANNELS_PARAM),
    )
}

fn poly_control_out(name: &str) -> Port {
    Port::output(
        name,
        SignalType::Control,
        ChannelCount::param(CHANNELS_PARAM),
    )
}

fn event_in(name: &str) -> Port {
    Port::input(name, SignalType::Event, MONO)
}

fn event_out(name: &str) -> Port {
    Port::output(name, SignalType::Event, MONO)
}

/// A control input port carrying the default, range and unit of the tunable
/// parameter it replaces.
fn tunable(name: &str, default: f64, min: f64, max: f64, unit: &str) -> Port {
    control_in(name).with_control_default(bounded(default, min, max).with_unit(unit))
}

/// A control input the DSP reads as a position from 0 to 1.
fn normalized(name: &str, default: f64) -> Port {
    tunable(name, default, 0.0, 1.0, ControlDefault::UNIT_NORMALIZED)
}

fn bounded(default: f64, min: f64, max: f64) -> ControlDefault {
    ControlDefault::new(default).with_min(min).with_max(max)
}

fn defaulted(name: &str, default: f64) -> Port {
    control_in(name).with_control_default(ControlDefault::new(default))
}

/// A control input the DSP latches when a note or trigger starts, so a change
/// is heard from the next one.
fn latched(port: Port) -> Port {
    port.with_update_timing(ParameterUpdateTiming::NextEvent)
}

/// A zero-latency primitive. Stating latency at construction means no builtin is
/// ever implicitly zero.
fn primitive(name: &str) -> GraphDefinition {
    GraphDefinition::new(name).with_latency(LatencySpec::Zero)
}

fn channel_primitive(name: &str) -> GraphDefinition {
    primitive(name).with_static_param(
        StaticParam::new(CHANNELS_PARAM, StaticType::Int).with_default(StaticValue::Int(1)),
    )
}

fn mono_stereo_primitive(name: &str) -> GraphDefinition {
    primitive(name).with_static_param(
        StaticParam::new(CHANNELS_PARAM, StaticType::Int)
            .with_default(StaticValue::Int(2))
            .with_allowed_values(["1", "2"]),
    )
}

fn enum_param(name: &str, default: &str, allowed_values: &[&str]) -> StaticParam {
    StaticParam::new(name, StaticType::Enum)
        .with_default(StaticValue::Enum(default.to_string()))
        .with_allowed_values(allowed_values.iter().copied())
}

/// The kernel registry of all builtins with their ports, control defaults, and
/// declared latency.
pub fn builtin_registry() -> DefinitionRegistry {
    let mut registry = DefinitionRegistry::new();
    for definition in builtin_definitions() {
        registry = registry
            .with_definition(definition.with_category(super::DefinitionCategory::Primitive));
    }
    registry
}

fn builtin_definitions() -> Vec<GraphDefinition> {
    vec![
        primitive(names::MIDI_INPUT).with_port(event_out(ports::EVENTS)),
        channel_primitive(names::OSCILLATOR)
            .with_static_param(enum_param(
                WAVEFORM_PARAMETER,
                WAVEFORM_SAW,
                &[
                    WAVEFORM_SAW,
                    WAVEFORM_SINE,
                    WAVEFORM_TRIANGLE,
                    WAVEFORM_SQUARE,
                    WAVEFORM_CLEAN_SAW,
                    WAVEFORM_TRANSISTOR_SQUARE,
                ],
            ))
            .with_static_param(enum_param(
                PHASE_MODE_PARAMETER,
                PHASE_MODE_RETRIGGER,
                &[PHASE_MODE_RETRIGGER, PHASE_MODE_FREE],
            ))
            .with_port(tunable(
                ports::PITCH,
                1.0,
                0.0,
                64.0,
                ControlDefault::UNIT_RATIO,
            ))
            .with_port(latched(normalized(ports::PHASE, OSCILLATOR_PHASE_DEFAULT)))
            .with_port(poly_audio_out(ports::AUDIO)),
        channel_primitive(names::GAIN)
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(tunable(
                ports::GAIN,
                1.0,
                GAIN_MIN,
                GAIN_MAX,
                ControlDefault::UNIT_GAIN,
            ))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        channel_primitive(names::AUDIO_MIXER)
            .with_port(poly_audio_in(ports::INPUTS).with_multiplicity(Multiplicity::Summing))
            .with_port(poly_audio_out(ports::MIX)),
        channel_primitive(names::CONTROL_MIXER)
            .with_port(poly_control_in(ports::INPUTS).with_multiplicity(Multiplicity::Summing))
            .with_port(poly_control_out(ports::SUM)),
        primitive(names::CONTROL_MULTIPLY)
            .with_port(defaulted(ports::BASE, CONTROL_MULTIPLY_DEFAULT_OPERAND))
            .with_port(defaulted(ports::FACTOR, CONTROL_MULTIPLY_DEFAULT_OPERAND))
            .with_port(control_out(ports::VALUE)),
        primitive(names::ADSR)
            .with_port(event_in(ports::GATE))
            .with_port(tunable(
                ports::ATTACK,
                ADSR_ATTACK_DEFAULT_MS,
                0.0,
                500.0,
                ControlDefault::UNIT_MS,
            ))
            .with_port(tunable(
                ports::DECAY,
                ADSR_DECAY_DEFAULT_MS,
                0.0,
                5000.0,
                ControlDefault::UNIT_MS,
            ))
            .with_port(normalized(ports::SUSTAIN, ADSR_SUSTAIN_DEFAULT))
            .with_port(tunable(
                ports::RELEASE,
                ADSR_RELEASE_DEFAULT_MS,
                0.0,
                10000.0,
                ControlDefault::UNIT_MS,
            ))
            .with_port(control_out(ports::VALUE)),
        primitive(names::SLEW)
            .with_port(control_in(ports::VALUE))
            .with_port(defaulted(ports::GLIDE, 0.0))
            .with_port(tunable(
                ports::TIME_MS,
                60.0,
                0.0,
                5000.0,
                ControlDefault::UNIT_MS,
            ))
            .with_port(control_out(ports::VALUE)),
        primitive(names::ACCENT_SWEEP)
            .with_port(control_in(ports::VALUE))
            .with_port(normalized(ports::RESONANCE, 0.0))
            .with_port(normalized(ports::THRESHOLD, ACCENT_SWEEP_THRESHOLD_DEFAULT))
            .with_port(control_out(ports::VALUE)),
        primitive(names::DRIFT)
            .with_static_param(
                StaticParam::new(DRIFT_SEED_PARAMETER, StaticType::Int)
                    .with_default(StaticValue::Int(DRIFT_DEFAULT_SEED as i64)),
            )
            .with_port(tunable(
                ports::RATE,
                DRIFT_RATE_DEFAULT_HZ,
                0.0,
                DRIFT_RATE_MAX_HZ,
                ControlDefault::UNIT_HZ,
            ))
            .with_port(tunable(
                ports::VARIANT,
                DRIFT_VARIANT_DEFAULT,
                0.0,
                DRIFT_VARIANT_MAX,
                ControlDefault::UNIT_GAIN,
            ))
            .with_port(control_out(ports::VALUE)),
        primitive(names::LFO)
            .with_port(defaulted(ports::RATE, 1.0))
            .with_port(control_out(ports::VALUE)),
        channel_primitive(names::FILTER)
            .with_static_param(enum_param(
                FILTER_ALGORITHM_PARAMETER,
                FILTER_ALGORITHM_MOOG,
                &[
                    FILTER_ALGORITHM_MOOG,
                    FILTER_ALGORITHM_DIODE_LADDER,
                    FILTER_ALGORITHM_BIQUAD,
                    FILTER_ALGORITHM_COMB,
                ],
            ))
            .with_static_param(enum_param(
                FILTER_MODE_PARAMETER,
                FILTER_MODE_LOWPASS,
                &[
                    FILTER_MODE_LOWPASS,
                    FILTER_MODE_HIGHPASS,
                    FILTER_MODE_PEAKING,
                ],
            ))
            .with_static_param(enum_param(
                FILTER_COMB_TYPE_PARAMETER,
                DYNAMICS_TOPOLOGY_FEEDBACK,
                &[DYNAMICS_TOPOLOGY_FEEDBACK, DYNAMICS_TOPOLOGY_FEEDFORWARD],
            ))
            .with_static_param(
                StaticParam::new(FILTER_ADJUSTMENTS_PARAMETER, StaticType::FilterAdjustments)
                    .with_default(StaticValue::FilterAdjustments(Vec::new())),
            )
            .with_static_param(
                StaticParam::new(FILTER_OVERSAMPLING_PARAMETER, StaticType::Int)
                    .with_default(StaticValue::Int(FILTER_OVERSAMPLING_OFF)),
            )
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(tunable(
                ports::CUTOFF,
                FILTER_CUTOFF_DEFAULT,
                0.0,
                FILTER_CUTOFF_MAX,
                ControlDefault::UNIT_NORMALIZED,
            ))
            .with_port(defaulted(ports::RESONANCE, FILTER_RESONANCE_DEFAULT))
            .with_port(defaulted(ports::GAIN, FILTER_GAIN_DEFAULT))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        channel_primitive(names::AUDIO_DELAY_ONE_SAMPLE)
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        channel_primitive(names::BLOCK_DELAY)
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        primitive(names::CONTROL_DELAY)
            .with_port(control_in(ports::VALUE))
            .with_port(control_out(ports::VALUE)),
        // `script` declares its ports in YAML; the primitive itself has none.
        primitive(names::SCRIPT)
            .with_static_param(enum_param(
                SCRIPT_LANGUAGE_PARAMETER,
                SCRIPT_LANGUAGE_RHAI,
                &[SCRIPT_LANGUAGE_RHAI],
            ))
            .with_static_param(StaticParam::new(
                SCRIPT_SOURCE_PARAMETER,
                StaticType::String,
            )),
        channel_primitive(names::SAMPLER)
            .with_static_param(StaticParam::new(
                SAMPLE_RESOURCE_PARAM,
                StaticType::Resource(ResourceKind::Sample),
            ))
            .with_port(event_in(ports::TRIGGER))
            .with_port(defaulted(ports::RATE, 1.0))
            .with_port(latched(control_in(ports::START)))
            .with_port(control_in(ports::LOOP_ENABLED))
            .with_port(control_in(ports::LOOP_START))
            .with_port(control_in(ports::LOOP_END))
            .with_port(poly_audio_out(ports::AUDIO)),
        mono_stereo_primitive(names::SAMPLE_PLAYER)
            .with_static_param(StaticParam::new("source", StaticType::String))
            .with_static_param(StaticParam::new("region", StaticType::String))
            .with_static_param(enum_param(
                "mode",
                "one_shot",
                &["one_shot", "gated", "looped"],
            ))
            .with_static_param(enum_param(
                INTERPOLATION_PARAMETER,
                INTERPOLATION_LINEAR,
                &["nearest", INTERPOLATION_LINEAR, INTERPOLATION_CUBIC],
            ))
            .with_port(event_in(ports::TRIGGER))
            .with_port(event_in(ports::GATE))
            .with_port(tunable(
                ports::PITCH_RATIO,
                1.0,
                0.125,
                8.0,
                ControlDefault::UNIT_RATIO,
            ))
            .with_port(latched(tunable(
                ports::START_OFFSET,
                0.0,
                0.0,
                1.0,
                ControlDefault::UNIT_NORMALIZED,
            )))
            .with_port(tunable(
                ports::LEVEL,
                1.0,
                0.0,
                4.0,
                ControlDefault::UNIT_GAIN,
            ))
            .with_port(tunable(
                ports::PAN,
                0.0,
                -1.0,
                1.0,
                ControlDefault::UNIT_NORMALIZED,
            ))
            .with_port(poly_audio_out(ports::AUDIO)),
        primitive(names::SAMPLE_ZONE_SELECTOR)
            .with_static_param(StaticParam::new("sample_map", StaticType::String))
            .with_static_param(enum_param(
                "selection_mode",
                "first_match",
                &[
                    "first_match",
                    "round_robin",
                    "random_weighted",
                    "round_robin_then_random",
                ],
            ))
            .with_static_param(
                StaticParam::new("selection_seed", StaticType::Int)
                    .with_default(StaticValue::Int(0)),
            )
            .with_port(event_in(ports::NOTE))
            .with_port(latched(tunable(
                ports::VARIATION,
                0.0,
                0.0,
                1.0,
                ControlDefault::UNIT_NORMALIZED,
            )))
            .with_port(event_out(ports::SELECTED_ZONE)),
        mono_stereo_primitive(names::SAMPLE_SLICER)
            .with_static_param(StaticParam::new("source", StaticType::String))
            .with_static_param(StaticParam::new("slice_table", StaticType::String))
            .with_port(event_in(ports::TRIGGER))
            .with_port(latched(defaulted(ports::SLICE_INDEX, 0.0)))
            .with_port(tunable(
                ports::PITCH_RATIO,
                1.0,
                0.125,
                8.0,
                ControlDefault::UNIT_RATIO,
            ))
            .with_port(tunable(
                ports::LEVEL,
                1.0,
                0.0,
                4.0,
                ControlDefault::UNIT_GAIN,
            ))
            .with_port(poly_audio_out(ports::AUDIO)),
        {
            let mut player = mono_stereo_primitive(names::SAMPLE_MAP_PLAYER)
                .with_static_param(StaticParam::new("sample_map", StaticType::String))
                .with_static_param(
                    StaticParam::new("max_voices", StaticType::Int)
                        .with_default(StaticValue::Int(16)),
                )
                .with_static_param(enum_param(
                    "voice_steal",
                    "oldest",
                    &["oldest", "quietest", "reject_new"],
                ))
                .with_static_param(enum_param("choke_mode", "cut", &["cut", "fade", "release"]))
                .with_static_param(
                    StaticParam::new("choke_fade_ms", StaticType::Int)
                        .with_default(StaticValue::Int(5)),
                )
                .with_port(event_in(ports::NOTE))
                .with_port(tunable(
                    ports::PITCH_RATIO,
                    1.0,
                    0.125,
                    8.0,
                    ControlDefault::UNIT_RATIO,
                ))
                .with_port(latched(tunable(
                    ports::START_OFFSET,
                    0.0,
                    0.0,
                    1.0,
                    ControlDefault::UNIT_NORMALIZED,
                )))
                .with_port(tunable(
                    ports::LEVEL,
                    1.0,
                    0.0,
                    4.0,
                    ControlDefault::UNIT_GAIN,
                ))
                .with_port(tunable(
                    ports::PAN,
                    0.0,
                    -1.0,
                    1.0,
                    ControlDefault::UNIT_NORMALIZED,
                ))
                .with_port(latched(tunable(
                    ports::VARIATION,
                    0.0,
                    0.0,
                    1.0,
                    ControlDefault::UNIT_NORMALIZED,
                )));
            for group in 1..=names::SAMPLE_MAP_CONTROL_GROUPS {
                for (control, default, min, max, unit, timing) in [
                    (
                        ports::PITCH_RATIO,
                        1.0,
                        0.125,
                        8.0,
                        ControlDefault::UNIT_RATIO,
                        ParameterUpdateTiming::Live,
                    ),
                    (
                        ports::START_OFFSET,
                        0.0,
                        0.0,
                        1.0,
                        ControlDefault::UNIT_NORMALIZED,
                        ParameterUpdateTiming::NextEvent,
                    ),
                    (
                        ports::LEVEL,
                        1.0,
                        0.0,
                        4.0,
                        ControlDefault::UNIT_GAIN,
                        ParameterUpdateTiming::Live,
                    ),
                    (
                        ports::PAN,
                        0.0,
                        -1.0,
                        1.0,
                        ControlDefault::UNIT_NORMALIZED,
                        ParameterUpdateTiming::Live,
                    ),
                    (
                        ports::VARIATION,
                        0.0,
                        0.0,
                        1.0,
                        ControlDefault::UNIT_NORMALIZED,
                        ParameterUpdateTiming::NextEvent,
                    ),
                ] {
                    let port =
                        tunable(&format!("group_{group}_{control}"), default, min, max, unit);
                    player = player.with_port(port.with_update_timing(timing));
                }
            }
            player.with_port(poly_audio_out(ports::AUDIO))
        },
        primitive(names::NOTE_TO_RATE)
            .with_port(event_in(ports::EVENTS))
            .with_port(control_out(ports::RATE)),
        primitive(names::EVENT_FILTER)
            .with_static_param(enum_param(
                EVENT_FILTER_SELECTOR_PARAMETER,
                EVENT_FILTER_SELECTOR_DEFAULT,
                &[EVENT_FILTER_NOTE_SELECTOR],
            ))
            .with_static_param(StaticParam::new(
                EVENT_FILTER_NOTE_PARAMETER,
                StaticType::Int,
            ))
            .with_port(event_in(ports::EVENTS_IN))
            .with_port(event_out(ports::EVENTS_OUT)),
        channel_primitive(names::DYNAMICS_PROCESSOR)
            .with_static_param(enum_param(
                DYNAMICS_MODE_PARAMETER,
                DYNAMICS_MODE_LEVEL,
                &[DYNAMICS_MODE_LEVEL, DYNAMICS_MODE_TRANSIENT],
            ))
            .with_static_param(enum_param(
                DYNAMICS_DETECTION_PARAMETER,
                DETECTION_MODE_PEAK,
                &[DETECTION_MODE_PEAK, DETECTION_MODE_RMS],
            ))
            .with_static_param(enum_param(
                DYNAMICS_TOPOLOGY_PARAMETER,
                DYNAMICS_TOPOLOGY_FEEDFORWARD,
                &[DYNAMICS_TOPOLOGY_FEEDFORWARD, DYNAMICS_TOPOLOGY_FEEDBACK],
            ))
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(control_in(ports::SIDECHAIN_IN))
            .with_port(defaulted(ports::THRESHOLD, 0.3))
            .with_port(defaulted(ports::BELOW_RATIO, 0.05))
            .with_port(defaulted(ports::ABOVE_RATIO, 0.077))
            .with_port(defaulted(ports::ATTACK, 0.05))
            .with_port(defaulted(ports::RELEASE, 0.1))
            .with_port(defaulted(ports::KNEE, 0.0))
            .with_port(defaulted(ports::MAKEUP_GAIN, 0.0))
            .with_port(defaulted(ports::ATTACK_GAIN, 0.5))
            .with_port(defaulted(ports::SUSTAIN_GAIN, 0.5))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        channel_primitive(names::SATURATOR)
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(normalized(ports::DRIVE, SATURATOR_DRIVE_DEFAULT))
            .with_port(normalized(ports::BIAS, SATURATOR_BIAS_DEFAULT))
            .with_port(normalized(
                ports::CURVE_SELECT,
                SATURATOR_CURVE_SELECT_DEFAULT,
            ))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        primitive(names::SEMITONES_TO_RATIO)
            .with_port(tunable(
                ports::SEMITONES,
                SEMITONES_TO_RATIO_DEFAULT,
                SEMITONES_TO_RATIO_MIN,
                SEMITONES_TO_RATIO_MAX,
                ControlDefault::UNIT_SEMITONES,
            ))
            .with_port(control_out(ports::RATIO)),
        convolution(),
        channel_primitive(names::FREQUENCY_SPLITTER)
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(defaulted(ports::CROSSOVER_HZ, 0.2))
            .with_port(poly_audio_out(ports::LOW))
            .with_port(poly_audio_out(ports::MID))
            .with_port(poly_audio_out(ports::HIGH)),
        spectral_processor(),
        mono_stereo_primitive(names::ECHO)
            .with_static_param(enum_param(
                INTERPOLATION_PARAMETER,
                INTERPOLATION_LINEAR,
                &[INTERPOLATION_LINEAR, INTERPOLATION_CUBIC],
            ))
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(defaulted(ports::TIME_LEFT_MS, 0.3))
            .with_port(defaulted(ports::TIME_RIGHT_MS, 0.3))
            .with_port(defaulted(ports::FEEDBACK, 0.5))
            .with_port(defaulted(ports::DAMPING_CUTOFF, 0.5))
            .with_port(defaulted(ports::WET, 0.7))
            .with_port(defaulted(ports::DRY, 0.5))
            .with_port(control_in(ports::SYNC_DIVISION))
            .with_port(control_in(ports::PING_PONG))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        mono_stereo_primitive(names::REVERB)
            .with_static_param(enum_param(
                INTERPOLATION_PARAMETER,
                INTERPOLATION_LINEAR,
                &[INTERPOLATION_LINEAR, INTERPOLATION_CUBIC],
            ))
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(defaulted(ports::DECAY_TIME, 0.35))
            .with_port(defaulted(ports::ROOM_SIZE, 0.7))
            .with_port(defaulted(ports::PRE_DELAY, 0.0))
            .with_port(defaulted(ports::DAMPING, 0.3))
            .with_port(defaulted(ports::DIFFUSION, 0.5))
            .with_port(defaulted(ports::STEREO_WIDTH, 0.5))
            .with_port(defaulted(ports::WET, 0.7))
            .with_port(defaulted(ports::DRY, 0.5))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        channel_primitive(names::NOISE)
            .with_static_param(
                StaticParam::new(NOISE_SEED_PARAMETER, StaticType::Int)
                    .with_default(StaticValue::Int(NOISE_DEFAULT_SEED as i64)),
            )
            .with_port(poly_audio_out(ports::AUDIO)),
        channel_primitive(names::IMPULSE)
            .with_port(event_in(ports::TRIGGER))
            .with_port(poly_audio_out(ports::AUDIO)),
        // `multiply`'s second input is an audio-rate gain, not a control port.
        channel_primitive(names::MULTIPLY)
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(poly_audio_in(ports::GAIN))
            .with_port(poly_audio_out(ports::AUDIO_OUT)),
        primitive(names::NOTE_TO_CONTROL)
            .with_port(event_in(ports::EVENTS))
            .with_port(control_out(ports::FREQUENCY))
            .with_port(control_out(ports::PITCH_RATIO))
            .with_port(event_out(ports::GATE))
            .with_port(control_out(ports::VELOCITY))
            .with_port(control_out(ports::SLIDE)),
        channel_primitive(names::ENVELOPE_FOLLOWER)
            .with_static_param(enum_param(
                DETECTION_MODE_PARAMETER,
                DETECTION_MODE_PEAK,
                &[DETECTION_MODE_PEAK, DETECTION_MODE_RMS],
            ))
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(defaulted(ports::ATTACK, 5.0))
            .with_port(defaulted(ports::RELEASE, 50.0))
            .with_port(defaulted(ports::AMOUNT, 1.0))
            .with_port(defaulted(ports::OFFSET, 0.0))
            .with_port(defaulted(ports::INVERT, 0.0))
            .with_port(Port::output(
                ports::VALUE,
                SignalType::Control,
                ChannelCount::param(CHANNELS_PARAM),
            )),
        primitive(names::CURVE_MAPPER)
            .with_static_param(enum_param(
                CURVE_PARAMETER,
                CURVE_LINEAR,
                &[
                    CURVE_LINEAR,
                    CURVE_EXPONENTIAL,
                    CURVE_LOGARITHMIC,
                    CURVE_S_CURVE,
                    CURVE_SOFT_CLIP,
                    CURVE_HARD_CLIP,
                    CURVE_STEP,
                ],
            ))
            .with_static_param(
                StaticParam::new(STEPS_PARAMETER, StaticType::Int).with_default(StaticValue::Int(
                    crate::curve_mapper::CurveMapper::DEFAULT_STEPS as i64,
                )),
            )
            .with_port(control_in(ports::VALUE))
            .with_port(tunable(
                ports::AMOUNT,
                1.0,
                0.0,
                1.0,
                ControlDefault::UNIT_NORMALIZED,
            ))
            .with_port(tunable(
                ports::BIAS,
                0.0,
                -1.0,
                1.0,
                ControlDefault::UNIT_NORMALIZED,
            ))
            .with_port(tunable(
                ports::SCALE,
                1.0,
                -64.0,
                64.0,
                ControlDefault::UNIT_GAIN,
            ))
            .with_port(tunable(
                ports::OFFSET,
                0.0,
                -64.0,
                64.0,
                ControlDefault::UNIT_NORMALIZED,
            ))
            .with_port(control_out(ports::VALUE)),
        primitive(names::DECAY)
            .with_static_param(enum_param(
                CURVE_PARAMETER,
                CURVE_EXPONENTIAL,
                &[CURVE_LINEAR, CURVE_EXPONENTIAL],
            ))
            .with_port(event_in(ports::TRIGGER))
            .with_port(tunable(
                ports::TIME_MS,
                100.0,
                1.0,
                5000.0,
                ControlDefault::UNIT_MS,
            ))
            .with_port(control_out(ports::VALUE)),
        // Compiler-generated by flattening (§2.5); declared here so the bridge
        // can lower it and so an authored instance validates like any other.
        channel_primitive(names::CONTROL_TO_AUDIO)
            .with_port(poly_control_in(ports::IN))
            .with_port(poly_audio_out(ports::OUT)),
        compensation_delay(),
        channel_primitive(names::FEEDBACK_DELAY)
            .with_static_param(StaticParam::new(DELAY_SAMPLES_PARAM, StaticType::Int))
            .with_latency(LatencySpec::StaticParam {
                name: DELAY_SAMPLES_PARAM.to_string(),
                minus: 0,
            })
            .with_port(poly_audio_in(ports::AUDIO_IN))
            .with_port(control_in(ports::VALUE))
            .with_port(poly_audio_out(ports::AUDIO_OUT))
            .with_port(control_out(ports::VALUE)),
        primitive(POLY_DEFINITION)
            .with_static_param(StaticParam::new(
                POLY_WRAPPED_DEFINITION_PARAM,
                StaticType::String,
            ))
            .with_static_param(StaticParam::new(POLY_MAX_VOICES_PARAM, StaticType::Int))
            .with_static_param(
                StaticParam::new(POLY_ALLOCATION_PARAM, StaticType::Enum).with_allowed_values([
                    POLY_ALLOCATION_OLDEST_STEAL,
                    POLY_ALLOCATION_QUIETEST_STEAL,
                    POLY_ALLOCATION_REJECT_NEW,
                ]),
            )
            .with_port(event_in(POLY_NOTE_EVENTS_INPUT)),
        primitive(VOICE_INTRINSIC_DEFINITION)
            .with_port(control_out(VOICE_NOTE_OUTPUT))
            .with_port(control_out(VOICE_VELOCITY_OUTPUT))
            .with_port(event_out(VOICE_GATE_OUTPUT)),
    ]
}

/// Spectral processor: latency is `fft_size - 1` samples, driven by the
/// `fft_size` static parameter.
fn spectral_processor() -> GraphDefinition {
    GraphDefinition::new(names::SPECTRAL_PROCESSOR)
        .with_static_param(
            StaticParam::new(CHANNELS_PARAM, StaticType::Int).with_default(StaticValue::Int(1)),
        )
        .with_static_param(
            StaticParam::new(SPECTRAL_FFT_SIZE_PARAM, StaticType::Int)
                .with_default(StaticValue::Int(SPECTRAL_DEFAULT_FFT_SIZE as i64)),
        )
        .with_static_param(enum_param(
            SPECTRAL_MODE_PARAMETER,
            SPECTRAL_MODE_GATE,
            &[SPECTRAL_MODE_GATE, SPECTRAL_MODE_PASSTHROUGH],
        ))
        .with_static_param(enum_param(
            SPECTRAL_WINDOW_PARAMETER,
            SPECTRAL_WINDOW_HANN,
            &[SPECTRAL_WINDOW_HANN],
        ))
        .with_latency(LatencySpec::StaticParam {
            name: SPECTRAL_FFT_SIZE_PARAM.to_string(),
            minus: SPECTRAL_LATENCY_OFFSET,
        })
        .with_port(poly_audio_in(ports::AUDIO_IN))
        .with_port(tunable(
            ports::THRESHOLD,
            SPECTRAL_DEFAULT_THRESHOLD_DB,
            -100.0,
            0.0,
            ControlDefault::UNIT_DB,
        ))
        .with_port(tunable(
            ports::MIX,
            1.0,
            0.0,
            1.0,
            ControlDefault::UNIT_NORMALIZED,
        ))
        .with_port(poly_audio_out(ports::AUDIO_OUT))
}

/// Uniformly-partitioned overlap-add convolution: latency is one partition
/// block, sourced from the DSP's own block size so the two never drift.
fn convolution() -> GraphDefinition {
    GraphDefinition::new(names::CONVOLUTION)
        .with_static_param(
            StaticParam::new(CHANNELS_PARAM, StaticType::Int).with_default(StaticValue::Int(1)),
        )
        .with_static_param(StaticParam::new(
            IMPULSE_RESPONSE_RESOURCE_PARAM,
            StaticType::Resource(ResourceKind::ImpulseResponse),
        ))
        .with_latency(LatencySpec::Samples(Convolution::BLOCK_SIZE as u32))
        .with_port(poly_audio_in(ports::AUDIO_IN))
        .with_port(defaulted(ports::MIX, 1.0))
        .with_port(poly_audio_out(ports::AUDIO_OUT))
}

fn compensation_delay() -> GraphDefinition {
    GraphDefinition::new(names::COMPENSATION_DELAY)
        .with_static_param(
            StaticParam::new(CHANNELS_PARAM, StaticType::Int).with_default(StaticValue::Int(1)),
        )
        .with_static_param(StaticParam::new(DELAY_SAMPLES_PARAM, StaticType::Int))
        .with_latency(LatencySpec::StaticParam {
            name: DELAY_SAMPLES_PARAM.to_string(),
            minus: 0,
        })
        .with_port(poly_audio_in(ports::AUDIO_IN))
        .with_port(poly_audio_out(ports::AUDIO_OUT))
}

#[cfg(test)]
mod tests;
