use crate::builtins::module_kind::ModuleKind;
use crate::compiled_patch::{
    CompiledConstruction, CompiledNode, CompiledResourceHandles, CompiledScriptLanguage,
};
#[cfg(test)]
use crate::compiled_patch::{
    CompiledFilterAlgorithm, CompiledNodeData, CompiledSampleZone, SampleInterpolation,
    SampleMapKeyLookup, SampleResourceHandle, SampleSelectionMode,
};
#[cfg(test)]
use crate::convolution::Convolution;
#[cfg(test)]
use crate::crossover::LinkwitzRiley4;
#[cfg(test)]
use crate::curve_mapper::CurveMapper;
#[cfg(test)]
use crate::decay::DecayCurve;
#[cfg(test)]
use crate::dynamics_processor::DynamicsProcessor;
#[cfg(test)]
use crate::echo::Echo;
#[cfg(test)]
use crate::envelope_follower::{DetectionMode, EnvelopeFollower};
#[cfg(test)]
use crate::filter::{BiquadFilter, BiquadMode, CombFilter, FilterAlgorithm, MoogLadder};
#[cfg(test)]
use crate::graph::ModuleNode;
use crate::graph::SignalType;
#[cfg(test)]
use crate::kernel::document::{SampleRegion, SampleSlice};
#[cfg(test)]
use crate::oscillator::Waveform;
#[cfg(test)]
use crate::reverb::Reverb;
use crate::sample::PreparedSamplerAssets;
#[cfg(test)]
use crate::saturator::Saturator;
use crate::script::{RhaiScriptRuntime, ScriptModuleState, ScriptRuntimeLimits};
use crate::spectral::SpectralProcessor;

pub(super) enum PerModuleState {
    #[cfg(test)]
    Oscillator {
        phase: f32,
        sample_rate: f32,
        waveform: Waveform,
    },
    #[cfg(test)]
    Lfo {
        phase: f32,
        sample_rate: f32,
    },
    #[cfg(test)]
    Adsr {
        level: f32,
        gate_active: bool,
        release_start_frame: u64,
        release_start_level: f32,
        sample_rate: f32,
    },
    #[cfg(test)]
    Vca,
    #[cfg(test)]
    Slew {
        current: f32,
        sample_rate: f32,
    },
    /// Stateless control→audio promotion (see `unify-graph-kernel` §2.5).
    #[cfg(test)]
    ControlToAudio,
    /// Structural boundary; child processing starts in task 4.3.
    Poly,
    /// Compiler-injected source whose prepared output buffers/queue are filled
    /// directly by its owning poly runtime region.
    VoiceIntrinsics,
    #[cfg(test)]
    CompensationDelay {
        samples: Box<[Box<[f32]>]>,
        positions: Box<[usize]>,
    },
    #[cfg(test)]
    FeedbackDelay {
        samples: Box<[Box<[f32]>]>,
        position: usize,
    },
    #[cfg(test)]
    AudioOutput,
    #[cfg(test)]
    MidiInput,
    #[cfg(test)]
    NoteToRate {
        rate: f32,
    },
    #[cfg(test)]
    AudioMixer,
    // Intentionally monophonic until the engine has generic per-voice bus support.
    #[cfg(test)]
    Sampler {
        sample: Option<SampleResourceHandle>,
        position: f32,
        active: bool,
    },
    #[cfg(test)]
    SamplePlayer {
        sample: Option<SampleResourceHandle>,
        region: SampleRegion,
        mode: String,
        interpolation: SampleInterpolation,
        playback_rate_scale: f64,
        position: f64,
        active: bool,
    },
    #[cfg(test)]
    SampleSlicer {
        sample: Option<SampleResourceHandle>,
        slices: Box<[SampleSlice]>,
        playback_rate_scale: f64,
        selected_slice: usize,
        position: f64,
        active: bool,
    },
    #[cfg(test)]
    SampleMapPlayer {
        zones: Box<[CompiledSampleZone]>,
        key_candidates: SampleMapKeyLookup,
        selection_mode: SampleSelectionMode,
        reject_new_while_active: bool,
        round_robin_counters: Box<[usize]>,
        initial_seed: u64,
        rng_state: u64,
        selected_zone: Option<usize>,
        selected_note: Option<u8>,
        selected_pitch_ratio: f64,
        position: f64,
        active: bool,
    },
    #[cfg(test)]
    DynamicsProcessor {
        processors: Box<[DynamicsProcessor]>,
    },
    #[cfg(test)]
    Saturator {
        processor: Saturator,
    },
    #[cfg(test)]
    Convolution {
        processors: Box<[Convolution]>,
    },
    #[cfg(test)]
    Filter {
        filters: Box<[Box<dyn FilterAlgorithm>]>,
        sample_rate: f64,
    },
    #[cfg(test)]
    Echo {
        processor: Echo,
        #[cfg(test)]
        sample_rate: f64,
    },
    #[cfg(test)]
    Reverb {
        processor: Box<Reverb>,
        #[cfg(test)]
        sample_rate: f64,
    },
    #[cfg(test)]
    FrequencySplitter {
        filters: Box<[(LinkwitzRiley4, LinkwitzRiley4)]>,
        sample_rate: f64,
    },
    SpectralProcessor {
        processor: SpectralProcessor,
    },
    #[cfg(test)]
    Noise {
        states: Box<[u32]>,
        initial_seed: u32,
    },
    #[cfg(test)]
    Impulse,
    #[cfg(test)]
    Multiply,
    #[cfg(test)]
    NoteToControl {
        gate_active: bool,
        current_note: Option<u8>,
        current_velocity: f32,
        current_frequency: f32,
        current_pitch_ratio: f32,
        current_slide: bool,
    },
    #[cfg(test)]
    EventFilter {
        note: Option<u8>,
    },
    #[cfg(test)]
    EnvelopeFollower {
        detector: EnvelopeFollower,
        mode: DetectionMode,
    },
    #[cfg(test)]
    CurveMapper {
        mapper: CurveMapper,
    },
    #[cfg(test)]
    Decay {
        level: f32,
        triggered: bool,
        elapsed_frames: u64,
        sample_rate: f32,
        curve: DecayCurve,
    },
    Script {
        runtime: Box<RhaiScriptRuntime>,
        state: ScriptModuleState,
        #[cfg(test)]
        control_inputs: Vec<String>,
    },
}

impl PerModuleState {
    #[cfg(test)]
    pub(super) fn reset_voice(&mut self) {
        match self {
            Self::Adsr {
                level,
                gate_active,
                release_start_frame,
                release_start_level,
                ..
            } => {
                *level = 0.0;
                *gate_active = false;
                *release_start_frame = 0;
                *release_start_level = 0.0;
            }
            Self::Slew { current, .. } => *current = 0.0,
            Self::Lfo { phase, .. } => *phase = 0.0,
            Self::CompensationDelay { samples, positions } => {
                for channel in samples.iter_mut() {
                    channel.fill(0.0);
                }
                positions.fill(0);
            }
            Self::FeedbackDelay { samples, position } => {
                for channel in samples.iter_mut() {
                    channel.fill(0.0);
                }
                *position = 0;
            }
            Self::NoteToRate { rate } => *rate = 1.0,
            Self::Sampler {
                position, active, ..
            } => {
                *position = 0.0;
                *active = false;
            }
            Self::SamplePlayer {
                position, active, ..
            } => {
                *position = 0.0;
                *active = false;
            }
            Self::SampleSlicer {
                selected_slice,
                position,
                active,
                ..
            } => {
                *selected_slice = 0;
                *position = 0.0;
                *active = false;
            }
            Self::SampleMapPlayer {
                round_robin_counters,
                initial_seed,
                rng_state,
                selected_zone,
                selected_note,
                selected_pitch_ratio,
                position,
                active,
                ..
            } => {
                round_robin_counters.fill(0);
                *rng_state = *initial_seed;
                *selected_zone = None;
                *selected_note = None;
                *selected_pitch_ratio = 1.0;
                *position = 0.0;
                *active = false;
            }
            Self::DynamicsProcessor { processors, .. } => {
                for processor in processors.iter_mut() {
                    processor.reset();
                }
            }
            Self::Convolution { processors } => {
                for processor in processors.iter_mut() {
                    processor.reset();
                }
            }
            Self::Filter { filters, .. } => {
                for filter in filters.iter_mut() {
                    filter.reset();
                }
            }
            Self::Echo { processor, .. } => processor.reset(),
            Self::Reverb { processor, .. } => processor.reset(),
            Self::FrequencySplitter { filters, .. } => {
                for (low, high) in filters.iter_mut() {
                    low.reset();
                    high.reset();
                }
            }
            Self::SpectralProcessor { processor } => processor.reset(),
            Self::Noise {
                states,
                initial_seed,
            } => {
                for (channel, state) in states.iter_mut().enumerate() {
                    *state = initial_seed.wrapping_add(channel as u32);
                }
            }
            Self::NoteToControl {
                gate_active,
                current_note,
                current_velocity,
                current_frequency,
                current_pitch_ratio,
                current_slide,
            } => {
                *gate_active = false;
                *current_note = None;
                *current_velocity = 0.0;
                *current_frequency = 0.0;
                *current_pitch_ratio = 0.0;
                *current_slide = false;
            }
            Self::EnvelopeFollower { detector, .. } => detector.reset(),
            Self::Decay {
                level,
                triggered,
                elapsed_frames,
                ..
            } => {
                *level = 0.0;
                *triggered = false;
                *elapsed_frames = 0;
            }
            Self::Script { state, .. } => *state = ScriptModuleState::default(),
            Self::Oscillator { .. }
            | Self::Vca
            | Self::ControlToAudio
            | Self::Poly
            | Self::VoiceIntrinsics
            | Self::MidiInput
            | Self::AudioMixer
            | Self::Saturator { .. }
            | Self::Impulse
            | Self::Multiply
            | Self::EventFilter { .. }
            | Self::CurveMapper { .. } => {}
            #[cfg(test)]
            Self::AudioOutput => {}
        }
    }

    #[cfg(test)]
    pub(super) fn reset_all(&mut self) {
        self.reset_voice();
        if let Self::Oscillator { phase, .. } = self {
            *phase = 0.0;
        }
    }

    #[cfg(test)]
    pub(super) fn new(
        module: &ModuleNode,
        sample_rate: f32,
        sampler_assets: &PreparedSamplerAssets,
    ) -> Self {
        let kind = ModuleKind::from_str(module.module_type())
            .unwrap_or_else(|| panic!("unknown module type: {}", module.module_type()));
        let data = CompiledNodeData::from_legacy(module).unwrap_or_else(|error| {
            panic!("module {} failed to prepare: {error}", module.id().as_str())
        });
        Self::from_kind(
            kind,
            module.id().as_str(),
            &data.construction,
            &data.resources,
            sample_rate,
            sampler_assets,
            1,
        )
    }

    pub(super) fn new_compiled(
        node: &CompiledNode,
        sample_rate: f32,
        sampler_assets: &PreparedSamplerAssets,
    ) -> Self {
        if node.module_kind == ModuleKind::Script {
            return Self::new_script_compiled(node);
        }

        Self::from_kind(
            node.module_kind,
            node.id.as_str(),
            &node.construction,
            &node.resources,
            sample_rate,
            sampler_assets,
            if node.module_kind == ModuleKind::FeedbackDelay {
                node.total_output_channel_count()
            } else {
                node.widest_output_channel_count()
            },
        )
    }

    fn from_kind(
        kind: ModuleKind,
        module_id: &str,
        construction: &CompiledConstruction,
        #[cfg_attr(not(test), allow(unused_variables))] resources: &CompiledResourceHandles,
        // Only test-only legacy state reads the clock.
        #[cfg_attr(not(test), allow(unused_variables))] sample_rate: f32,
        // Only test-only legacy state looks assets up here.
        #[cfg_attr(not(test), allow(unused_variables))] sampler_assets: &PreparedSamplerAssets,
        // Only test-only legacy state is sized per channel.
        #[cfg_attr(not(test), allow(unused_variables))] channels: usize,
    ) -> Self {
        match kind {
            ModuleKind::Script => {
                let CompiledConstruction::Script { language, source } = construction else {
                    panic!("script module {module_id} has mismatched construction data")
                };
                let runtime = match language {
                    CompiledScriptLanguage::Rhai => {
                        RhaiScriptRuntime::compile(source, ScriptRuntimeLimits::default())
                    }
                }
                .unwrap_or_else(|error| {
                    panic!("script module {module_id} failed to prepare: {error}")
                });
                PerModuleState::Script {
                    runtime: Box::new(runtime),
                    state: ScriptModuleState::default(),
                    #[cfg(test)]
                    control_inputs: Vec::new(),
                }
            }
            #[cfg(test)]
            ModuleKind::Oscillator => {
                let CompiledConstruction::Oscillator { waveform } = construction else {
                    panic!("oscillator module {module_id} has mismatched construction data")
                };
                PerModuleState::Oscillator {
                    phase: 0.0,
                    sample_rate,
                    waveform: *waveform,
                }
            }
            #[cfg(test)]
            ModuleKind::Adsr => PerModuleState::Adsr {
                level: 0.0,
                gate_active: false,
                release_start_frame: 0,
                release_start_level: 0.0,
                sample_rate,
            },
            #[cfg(test)]
            ModuleKind::Lfo => PerModuleState::Lfo {
                phase: 0.0,
                sample_rate,
            },
            #[cfg(test)]
            ModuleKind::Gain => PerModuleState::Vca,
            #[cfg(test)]
            ModuleKind::Slew => PerModuleState::Slew {
                current: 0.0,
                sample_rate,
            },
            #[cfg(test)]
            ModuleKind::ControlToAudio => PerModuleState::ControlToAudio,
            ModuleKind::Poly => PerModuleState::Poly,
            ModuleKind::VoiceIntrinsics => PerModuleState::VoiceIntrinsics,
            #[cfg(test)]
            ModuleKind::CompensationDelay => {
                let CompiledConstruction::CompensationDelay { samples } = construction else {
                    panic!("compensation delay module {module_id} has mismatched construction data")
                };
                PerModuleState::CompensationDelay {
                    samples: (0..channels)
                        .map(|_| vec![0.0; *samples].into_boxed_slice())
                        .collect::<Vec<_>>()
                        .into_boxed_slice(),
                    positions: vec![0; channels].into_boxed_slice(),
                }
            }
            #[cfg(test)]
            ModuleKind::FeedbackDelay => {
                let CompiledConstruction::FeedbackDelay { samples } = construction else {
                    panic!("feedback delay module {module_id} has mismatched construction data")
                };
                PerModuleState::FeedbackDelay {
                    samples: (0..channels)
                        .map(|_| vec![0.0; *samples].into_boxed_slice())
                        .collect::<Vec<_>>()
                        .into_boxed_slice(),
                    position: 0,
                }
            }
            #[cfg(test)]
            ModuleKind::AudioOutput => PerModuleState::AudioOutput,
            #[cfg(test)]
            ModuleKind::MidiInput => PerModuleState::MidiInput,
            #[cfg(test)]
            ModuleKind::NoteToRate => PerModuleState::NoteToRate { rate: 1.0 },
            #[cfg(test)]
            ModuleKind::AudioMixer | ModuleKind::ControlMixer => PerModuleState::AudioMixer,
            #[cfg(test)]
            ModuleKind::Sampler => PerModuleState::Sampler {
                sample: resources.sample.clone().or_else(|| {
                    sampler_assets
                        .get(module_id)
                        .cloned()
                        .map(SampleResourceHandle::new)
                }),
                position: 0.0,
                active: false,
            },
            #[cfg(test)]
            ModuleKind::SamplePlayer => {
                let CompiledConstruction::SamplePlayer {
                    region,
                    mode,
                    interpolation,
                    playback_rate_scale,
                } = construction
                else {
                    panic!("sample_player module {module_id} has mismatched construction data")
                };
                PerModuleState::SamplePlayer {
                    sample: resources.sample.clone(),
                    region: region.clone(),
                    mode: mode.clone(),
                    interpolation: *interpolation,
                    playback_rate_scale: *playback_rate_scale,
                    position: 0.0,
                    active: false,
                }
            }
            #[cfg(test)]
            ModuleKind::SampleSlicer => {
                let CompiledConstruction::SampleSlicer {
                    slices,
                    playback_rate_scale,
                } = construction
                else {
                    panic!("sample_slicer module {module_id} has mismatched construction data")
                };
                PerModuleState::SampleSlicer {
                    sample: resources.sample.clone(),
                    slices: slices.clone(),
                    playback_rate_scale: *playback_rate_scale,
                    selected_slice: 0,
                    position: 0.0,
                    active: false,
                }
            }
            #[cfg(test)]
            ModuleKind::SampleMapPlayer => {
                let CompiledConstruction::SampleMapPlayer {
                    zones,
                    key_candidates,
                    selection_mode,
                    group_count,
                    selection_seed,
                    reject_new_while_active,
                } = construction
                else {
                    panic!("sample_map_player module {module_id} has mismatched construction data")
                };
                PerModuleState::SampleMapPlayer {
                    zones: zones.clone(),
                    key_candidates: key_candidates.clone(),
                    selection_mode: *selection_mode,
                    reject_new_while_active: *reject_new_while_active,
                    round_robin_counters: vec![0; *group_count].into_boxed_slice(),
                    initial_seed: *selection_seed,
                    rng_state: *selection_seed,
                    selected_zone: None,
                    selected_note: None,
                    selected_pitch_ratio: 1.0,
                    position: 0.0,
                    active: false,
                }
            }
            #[cfg(test)]
            ModuleKind::DynamicsProcessor => {
                let CompiledConstruction::Dynamics {
                    mode,
                    detection,
                    topology,
                } = construction
                else {
                    panic!("dynamics module {module_id} has mismatched construction data")
                };
                let processors = (0..channels)
                    .map(|_| {
                        let mut processor = DynamicsProcessor::new(sample_rate as f64, 5.0, 50.0);
                        processor.set_mode(*mode);
                        processor.set_detection(*detection);
                        processor.set_topology(*topology);
                        processor
                    })
                    .collect();
                PerModuleState::DynamicsProcessor { processors }
            }
            #[cfg(test)]
            ModuleKind::Saturator => PerModuleState::Saturator {
                processor: Saturator::new(),
            },
            #[cfg(test)]
            ModuleKind::Convolution => {
                let ir = resources
                    .impulse_response
                    .as_ref()
                    .map(|handle| handle.sample().mono_mix().into_owned())
                    .or_else(|| {
                        sampler_assets
                            .get(module_id)
                            .map(|sample| sample.mono_mix().into_owned())
                    });
                let processors = (0..channels)
                    .map(|_| {
                        let mut processor = Convolution::new();
                        if let Some(ir) = ir.as_ref() {
                            processor.load_ir(ir.clone());
                        }
                        processor
                    })
                    .collect::<Vec<_>>()
                    .into_boxed_slice();
                PerModuleState::Convolution { processors }
            }
            #[cfg(test)]
            ModuleKind::Filter => {
                let CompiledConstruction::Filter { algorithm } = construction else {
                    panic!("filter module {module_id} has mismatched construction data")
                };
                let sample_rate_f64 = sample_rate as f64;

                let make_filter = || -> Box<dyn FilterAlgorithm> {
                    match algorithm {
                        CompiledFilterAlgorithm::Moog => Box::new(MoogLadder::new(sample_rate_f64)),
                        CompiledFilterAlgorithm::Biquad(bq_mode) => {
                            let norm = 1000.0 / sample_rate_f64;
                            match bq_mode {
                                BiquadMode::Peaking => {
                                    Box::new(BiquadFilter::new_peaking(norm, 0.707, 0.0))
                                }
                                BiquadMode::Highpass => {
                                    Box::new(BiquadFilter::new_highpass(norm, 0.707))
                                }
                                BiquadMode::Lowpass => {
                                    Box::new(BiquadFilter::new_lowpass(norm, 0.707))
                                }
                            }
                        }
                        CompiledFilterAlgorithm::Comb(comb_type) => Box::new(CombFilter::new(
                            (sample_rate_f64 / 440.0) as usize,
                            0.5,
                            *comb_type,
                        )),
                    }
                };
                PerModuleState::Filter {
                    filters: (0..channels)
                        .map(|_| make_filter())
                        .collect::<Vec<_>>()
                        .into_boxed_slice(),
                    sample_rate: sample_rate_f64,
                }
            }
            #[cfg(test)]
            ModuleKind::Echo => {
                let CompiledConstruction::Echo { interpolation } = construction else {
                    panic!("echo module {module_id} has mismatched construction data")
                };
                let mut processor = Echo::new(sample_rate as f64);
                processor.set_interpolation(*interpolation);
                PerModuleState::Echo {
                    processor,
                    #[cfg(test)]
                    sample_rate: sample_rate as f64,
                }
            }
            #[cfg(test)]
            ModuleKind::Reverb => {
                let CompiledConstruction::Reverb { interpolation } = construction else {
                    panic!("reverb module {module_id} has mismatched construction data")
                };
                let mut processor = Reverb::new(sample_rate as f64);
                processor.set_interpolation(*interpolation);
                PerModuleState::Reverb {
                    processor: Box::new(processor),
                    #[cfg(test)]
                    sample_rate: sample_rate as f64,
                }
            }
            #[cfg(test)]
            ModuleKind::FrequencySplitter => PerModuleState::FrequencySplitter {
                filters: (0..channels)
                    .map(|_| (LinkwitzRiley4::new(0.02), LinkwitzRiley4::new(0.08)))
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
                sample_rate: sample_rate as f64,
            },
            ModuleKind::SpectralProcessor => {
                let CompiledConstruction::SpectralProcessor { fft_size, mode } = construction
                else {
                    panic!("spectral module {module_id} has mismatched construction data")
                };
                PerModuleState::SpectralProcessor {
                    processor: SpectralProcessor::new(*fft_size, *mode),
                }
            }
            #[cfg(test)]
            ModuleKind::Noise => {
                let CompiledConstruction::Noise { seed } = construction else {
                    panic!("noise module {module_id} has mismatched construction data")
                };
                PerModuleState::Noise {
                    states: (0..channels)
                        .map(|channel| seed.wrapping_add(channel as u32))
                        .collect::<Vec<_>>()
                        .into_boxed_slice(),
                    initial_seed: *seed,
                }
            }
            #[cfg(test)]
            ModuleKind::Impulse => PerModuleState::Impulse,
            #[cfg(test)]
            ModuleKind::Multiply => PerModuleState::Multiply,
            #[cfg(test)]
            ModuleKind::NoteToControl => PerModuleState::NoteToControl {
                gate_active: false,
                current_note: None,
                current_velocity: 0.0,
                current_frequency: 0.0,
                current_pitch_ratio: 0.0,
                current_slide: false,
            },
            #[cfg(test)]
            ModuleKind::EventFilter => {
                let CompiledConstruction::EventFilter { note } = construction else {
                    panic!("event filter module {module_id} has mismatched construction data")
                };
                PerModuleState::EventFilter { note: *note }
            }
            #[cfg(test)]
            ModuleKind::EnvelopeFollower => {
                let CompiledConstruction::EnvelopeFollower { mode } = construction else {
                    panic!("envelope follower module {module_id} has mismatched construction data")
                };
                PerModuleState::EnvelopeFollower {
                    detector: EnvelopeFollower::new(sample_rate as f64, 5.0, 50.0, *mode),
                    mode: *mode,
                }
            }
            #[cfg(test)]
            ModuleKind::CurveMapper => {
                let CompiledConstruction::CurveMapper { curve, steps } = construction else {
                    panic!("curve mapper module {module_id} has mismatched construction data")
                };
                PerModuleState::CurveMapper {
                    mapper: CurveMapper::new(*curve, *steps),
                }
            }
            #[cfg(test)]
            ModuleKind::Decay => {
                let CompiledConstruction::Decay { curve } = construction else {
                    panic!("decay module {module_id} has mismatched construction data")
                };
                PerModuleState::Decay {
                    level: 0.0,
                    triggered: false,
                    elapsed_frames: 0,
                    sample_rate,
                    curve: *curve,
                }
            }
            ModuleKind::AudioDelayOneSample | ModuleKind::BlockDelay | ModuleKind::ControlDelay => {
                panic!("module kind {kind:?} does not have a per-module state variant")
            }
            // Only the test-only legacy path keeps enum state for these.
            #[cfg(not(test))]
            ModuleKind::Noise
            | ModuleKind::Saturator
            | ModuleKind::Gain
            | ModuleKind::Multiply
            | ModuleKind::AudioMixer
            | ModuleKind::ControlMixer
            | ModuleKind::CurveMapper
            | ModuleKind::CompensationDelay
            | ModuleKind::Oscillator
            | ModuleKind::Lfo
            | ModuleKind::Slew
            | ModuleKind::Filter
            | ModuleKind::DynamicsProcessor
            | ModuleKind::EnvelopeFollower
            | ModuleKind::FrequencySplitter
            | ModuleKind::Echo
            | ModuleKind::EventFilter
            | ModuleKind::Adsr
            | ModuleKind::Decay
            | ModuleKind::Impulse
            | ModuleKind::NoteToControl
            | ModuleKind::NoteToRate
            | ModuleKind::MidiInput
            | ModuleKind::Convolution
            | ModuleKind::Sampler
            | ModuleKind::SamplePlayer
            | ModuleKind::SampleSlicer
            | ModuleKind::ControlToAudio
            | ModuleKind::FeedbackDelay
            | ModuleKind::SampleMapPlayer
            | ModuleKind::Reverb => {
                unreachable!("registered module kind {kind:?} binds through module_runtime")
            }
        }
    }

    pub(super) fn new_script_compiled(node: &CompiledNode) -> Self {
        let CompiledConstruction::Script { language, source } = &node.construction else {
            panic!(
                "script module {} has mismatched construction data",
                node.id.as_str()
            )
        };
        let event_outputs: Vec<String> = node
            .output_port_names
            .iter()
            .zip(node.output_port_types.iter())
            .filter(|(_, signal_type)| **signal_type == SignalType::Event)
            .map(|(name, _)| name.clone())
            .collect();
        let control_outputs: Vec<String> = node
            .output_port_names
            .iter()
            .zip(node.output_port_types.iter())
            .filter(|(_, signal_type)| **signal_type == SignalType::Control)
            .map(|(name, _)| name.clone())
            .collect();
        #[cfg(test)]
        let control_inputs: Vec<String> = node
            .input_port_names
            .iter()
            .zip(node.input_port_types.iter())
            .filter(|(_, signal_type)| **signal_type == SignalType::Control)
            .map(|(name, _)| name.clone())
            .collect();

        let runtime = match language {
            CompiledScriptLanguage::Rhai => RhaiScriptRuntime::compile_with_output_ports(
                source,
                ScriptRuntimeLimits::default(),
                event_outputs,
                control_outputs,
            ),
        }
        .unwrap_or_else(|error| {
            panic!(
                "script module {} failed to prepare: {error}",
                node.id.as_str()
            )
        });

        PerModuleState::Script {
            runtime: Box::new(runtime),
            state: ScriptModuleState::default(),
            #[cfg(test)]
            control_inputs,
        }
    }
}
