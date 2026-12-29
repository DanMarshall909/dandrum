use super::event_queue::BoundedEventQueue;
use super::helpers::{normalized_end_position, normalized_position};
use super::outputs::BlockEvent;
use super::process_context::ProcessContext;
#[cfg(test)]
use super::state::PerModuleState;
use crate::compiled_patch::{SampleInterpolation, SampleSelectionMode};
use crate::decay::DecayCurve;
use crate::kernel::builtins::{
    ADSR_ATTACK_DEFAULT_MS, ADSR_DECAY_DEFAULT_MS, ADSR_RELEASE_DEFAULT_MS, ADSR_SUSTAIN_DEFAULT,
    FILTER_BASS_COMPENSATION_DEFAULT, FILTER_CUTOFF_DEFAULT, FILTER_DRIVE_DEFAULT,
    FILTER_GAIN_DEFAULT, FILTER_RESONANCE_DEFAULT, SATURATOR_BIAS_DEFAULT,
    SATURATOR_CURVE_SELECT_DEFAULT, SATURATOR_DRIVE_DEFAULT, SPECTRAL_DEFAULT_THRESHOLD_DB,
};
use crate::kernel::document::{SampleLoop, SampleRegion, SampleSlice};
use crate::oscillator::OSCILLATOR_BASE_HZ;
use crate::saturator::Saturator;
use crate::script::ScriptEvent;

const STEREO_CHANNELS: usize = 2;

pub(super) fn process_audio_mixer(context: &mut ProcessContext<'_>) {
    for channel in 0..context.output_count() {
        context
            .write_output_from_input(channel, channel, |sample| sample)
            .expect("audio mixer channel buffers should be available in supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_noise(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let rng_states = match state {
        PerModuleState::Noise { states, .. } => states,
        _ => unreachable!(),
    };
    process_noise_states(rng_states, context);
}

pub(super) fn process_noise_states(rng_states: &mut [u32], context: &mut ProcessContext<'_>) {
    for (channel, rng_state) in rng_states.iter_mut().enumerate() {
        for frame in 0..context.frames() {
            let mut x = *rng_state;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let sample = (x as f32) / (u32::MAX as f32) * 2.0 - 1.0;
            context
                .set_output_sample(channel, frame, sample)
                .expect("noise output channel should be available in supported arena step");
            *rng_state = x;
        }
    }
}

#[cfg(test)]
pub(super) fn process_sampler(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let PerModuleState::Sampler {
        sample,
        position,
        active,
    } = state
    else {
        unreachable!()
    };
    process_sampler_state(sample, position, active, context, events);
}

pub(super) fn process_sampler_state(
    sample: &Option<crate::compiled_patch::SampleResourceHandle>,
    position: &mut f32,
    active: &mut bool,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let frames = sample.as_ref().map_or(&[][..], |sample| sample.frames());
    let right_frames = sample.as_ref().and_then(|sample| sample.channel_frames(1));
    if frames.is_empty() {
        for frame in 0..context.frames() {
            for channel in 0..context.output_count() {
                context
                    .set_output_sample(channel, frame, 0.0)
                    .expect("sampler output channel should be available in supported arena step");
            }
        }
        return;
    }

    for frame in 0..context.frames() {
        for event in events
            .iter()
            .filter(|event| event.frame_offset as usize == frame)
        {
            if matches!(event.event, ScriptEvent::NoteOn { .. }) {
                *position = normalized_position(context.input_sample(1, frame, 0.0), frames.len());
                *active = true;
            }
        }

        let mut output = 0.0;
        if *active {
            let index = *position as usize;
            if index >= frames.len() {
                *active = false;
            } else {
                output = right_frames
                    .map_or(frames[index], |right| (frames[index] + right[index]) * 0.5);
                let rate = context.input_sample(0, frame, 1.0).max(0.0);
                *position += rate;
                if context.input_sample(2, frame, 0.0) > 0.5 {
                    let loop_start =
                        normalized_position(context.input_sample(3, frame, 0.0), frames.len());
                    let mut loop_end =
                        normalized_end_position(context.input_sample(4, frame, 1.0), frames.len());
                    if loop_end <= loop_start {
                        loop_end = frames.len() as f32;
                    }
                    while *position >= loop_end {
                        *position = loop_start + (*position - loop_end);
                    }
                } else if *position >= frames.len() as f32 {
                    *active = false;
                }
            }
        }
        for channel in 0..context.output_count() {
            context
                .set_output_sample(channel, frame, output)
                .expect("sampler output channel should be available in supported arena step");
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared signal kernel borrows independent prepared and reference state fields"
)]
pub(super) fn process_sample_player_state(
    sample: &Option<crate::compiled_patch::SampleResourceHandle>,
    region: &SampleRegion,
    mode: &str,
    interpolation: SampleInterpolation,
    playback_rate_scale: f64,
    position: &mut f64,
    active: &mut bool,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
    gate_events: &[BlockEvent],
) {
    let frames = sample.as_ref().map_or(&[][..], |sample| sample.frames());
    let right_frames = sample.as_ref().and_then(|sample| sample.channel_frames(1));
    let sample_rate = sample
        .as_ref()
        .map_or(0.0, |sample| f64::from(sample.sample_rate_hz()));
    let region_gain = 10.0_f64.powf(region.gain_db.unwrap_or(0.0) / 20.0) as f32;
    let fade_in_frames = (region.fade_in_ms.unwrap_or(0.0) * sample_rate / 1000.0).round() as usize;
    let fade_out_frames =
        (region.fade_out_ms.unwrap_or(0.0) * sample_rate / 1000.0).round() as usize;
    let loop_settings = if mode == "looped" {
        region.loop_settings.as_ref()
    } else {
        None
    };
    let crossfade_frames = loop_settings.map_or(0, |loop_settings| {
        let rate = sample.as_ref().map_or(0, |sample| sample.sample_rate_hz());
        let requested = loop_settings.crossfade_ms.unwrap_or(0.0) * f64::from(rate) / 1000.0;
        (requested.round() as usize)
            .min(((loop_settings.end_frame - loop_settings.start_frame) / 2) as usize)
    });
    for frame in 0..context.frames() {
        if events.iter().any(|event| {
            event.frame_offset as usize == frame
                && matches!(event.event, ScriptEvent::NoteOn { .. })
        }) {
            let start_offset = context.input_sample(1, frame, 0.0);
            let start_offset = if start_offset.is_finite() {
                start_offset.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let frame_offset =
                f64::from(start_offset) * (region.end_frame - region.start_frame - 1) as f64;
            *position = if region.reverse {
                (region.end_frame - 1) as f64 - frame_offset
            } else {
                region.start_frame as f64 + frame_offset
            };
            *active = true;
        }
        if mode != "one_shot"
            && gate_events.iter().any(|event| {
                event.frame_offset as usize == frame
                    && matches!(event.event, ScriptEvent::NoteOff { .. })
            })
        {
            *active = false;
        }
        let output = if *active {
            let index = *position as usize;
            if *position >= region.start_frame as f64
                && *position < region.end_frame as f64
                && index < frames.len()
            {
                let mut value = sample_loop_interpolated(
                    *position,
                    region,
                    loop_settings,
                    crossfade_frames,
                    |cursor| {
                        sample_mono_interpolated(
                            frames,
                            right_frames,
                            cursor,
                            region,
                            loop_settings,
                            interpolation,
                        )
                    },
                );
                value *=
                    sample_region_boundary_gain(region, *position, fade_in_frames, fade_out_frames);
                let ratio = context.input_sample(0, frame, 1.0);
                let ratio = if ratio.is_finite() {
                    ratio.clamp(0.125, 8.0)
                } else {
                    1.0
                };
                *position += if region.reverse {
                    -f64::from(ratio) * playback_rate_scale
                } else {
                    f64::from(ratio) * playback_rate_scale
                };
                if let Some(loop_settings) = loop_settings {
                    advance_sample_loop(position, region, loop_settings, crossfade_frames);
                } else if (region.reverse && *position < region.start_frame as f64)
                    || (!region.reverse && *position >= region.end_frame as f64)
                {
                    *active = false;
                }
                let level = context.input_sample(2, frame, 1.0);
                let level = if level.is_finite() {
                    level.clamp(0.0, 4.0)
                } else {
                    1.0
                };
                value * region_gain * level
            } else {
                *active = false;
                0.0
            }
        } else {
            0.0
        };
        let live_pan = context.input_sample(3, frame, 0.0);
        let live_pan = if live_pan.is_finite() {
            live_pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let pan = (region.pan.unwrap_or(0.0) as f32 + live_pan).clamp(-1.0, 1.0);
        for channel in 0..context.output_count() {
            let output = if context.output_count() == 2 {
                match channel {
                    0 => output * (1.0 - pan.max(0.0)),
                    _ => output * (1.0 + pan.min(0.0)),
                }
            } else {
                output
            };
            context
                .set_output_sample(channel, frame, output)
                .expect("sample player output channel is prepared");
        }
    }
}

fn sample_region_boundary_gain(
    region: &SampleRegion,
    position: f64,
    fade_in_frames: usize,
    fade_out_frames: usize,
) -> f32 {
    let (from_start, to_end) = if region.reverse {
        (
            (region.end_frame - 1) as f64 - position,
            position - region.start_frame as f64,
        )
    } else {
        (
            position - region.start_frame as f64,
            (region.end_frame - 1) as f64 - position,
        )
    };
    let fade = |distance: f64, frames: usize| {
        if frames == 0 {
            1.0
        } else if frames == 1 {
            if distance <= 0.0 { 0.0 } else { 1.0 }
        } else {
            (distance / (frames - 1) as f64).clamp(0.0, 1.0) as f32
        }
    };
    fade(from_start, fade_in_frames) * fade(to_end, fade_out_frames)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared signal kernel borrows independent prepared and reference state fields"
)]
pub(super) fn process_sample_slicer_state(
    sample: &Option<crate::compiled_patch::SampleResourceHandle>,
    slices: &[SampleSlice],
    playback_rate_scale: f64,
    selected_slice: &mut usize,
    position: &mut f64,
    active: &mut bool,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let frames = sample.as_ref().map_or(&[][..], |sample| sample.frames());
    let right_frames = sample.as_ref().and_then(|sample| sample.channel_frames(1));
    for frame in 0..context.frames() {
        if events.iter().any(|event| {
            event.frame_offset as usize == frame
                && matches!(event.event, ScriptEvent::NoteOn { .. })
        }) {
            let index = context.input_sample(0, frame, 0.0);
            if index.is_finite() && index >= 0.0 && index.fract() == 0.0 {
                if let Some(slice) = slices.get(index as usize) {
                    *selected_slice = index as usize;
                    *position = slice.start_frame as f64;
                    *active = true;
                } else {
                    *active = false;
                }
            } else {
                *active = false;
            }
        }
        let output = if *active {
            let slice = &slices[*selected_slice];
            if *position < slice.end_frame as f64 {
                let first = slice.start_frame as usize;
                let last = slice.end_frame as usize - 1;
                let base = (*position as usize).clamp(first, last);
                let fraction = (*position - base as f64) as f32;
                let left = frames[base] + fraction * (frames[(base + 1).min(last)] - frames[base]);
                let value = right_frames.map_or(left, |right| {
                    let right_sample =
                        right[base] + fraction * (right[(base + 1).min(last)] - right[base]);
                    (left + right_sample) * 0.5
                });
                let ratio = context.input_sample(1, frame, 1.0);
                *position += f64::from(if ratio.is_finite() {
                    ratio.clamp(0.125, 8.0)
                } else {
                    1.0
                }) * playback_rate_scale;
                if *position >= slice.end_frame as f64 {
                    *active = false;
                }
                value * context.input_sample(2, frame, 1.0)
            } else {
                *active = false;
                0.0
            }
        } else {
            0.0
        };
        for channel in 0..context.output_count() {
            context
                .set_output_sample(channel, frame, output)
                .expect("sample slicer output channel is prepared");
        }
    }
}

fn sample_interpolated(
    frames: &[f32],
    position: f64,
    region: &SampleRegion,
    loop_settings: Option<&SampleLoop>,
    interpolation: SampleInterpolation,
) -> f32 {
    let first = region.start_frame as i64;
    let last = region.end_frame as i64 - 1;
    let loop_window = loop_settings.filter(|settings| {
        position >= settings.start_frame as f64 && position < settings.end_frame as f64
    });
    let sample_index = |index: i64| -> usize {
        if let Some(settings) = loop_window {
            let start = settings.start_frame as i64;
            let length = (settings.end_frame - settings.start_frame) as i64;
            (start + (index - start).rem_euclid(length)) as usize
        } else {
            index.clamp(first, last) as usize
        }
    };
    if interpolation == SampleInterpolation::Nearest {
        return frames[sample_index(position.round() as i64)];
    }
    let base = position.floor() as i64;
    let fraction = (position - base as f64) as f32;
    let a = frames[sample_index(base)];
    let b = frames[sample_index(base + 1)];
    if interpolation == SampleInterpolation::Linear {
        return a + fraction * (b - a);
    }
    let before = frames[sample_index(base - 1)];
    let after = frames[sample_index(base + 2)];
    let f2 = fraction * fraction;
    let f3 = f2 * fraction;
    0.5 * ((3.0 * (a - b) + after - before) * f3
        + (2.0 * before + 4.0 * b - 5.0 * a - after) * f2
        + (b - before) * fraction
        + 2.0 * a)
}

fn sample_mono_interpolated(
    frames: &[f32],
    right_frames: Option<&[f32]>,
    position: f64,
    region: &SampleRegion,
    loop_settings: Option<&SampleLoop>,
    interpolation: SampleInterpolation,
) -> f32 {
    let left = sample_interpolated(frames, position, region, loop_settings, interpolation);
    right_frames.map_or(left, |right| {
        (left + sample_interpolated(right, position, region, loop_settings, interpolation)) * 0.5
    })
}

fn sample_loop_interpolated(
    position: f64,
    region: &SampleRegion,
    loop_settings: Option<&SampleLoop>,
    crossfade_frames: usize,
    sample: impl Fn(f64) -> f32,
) -> f32 {
    let Some(loop_settings) = loop_settings else {
        return sample(position);
    };
    let fade_start = loop_settings.end_frame as f64 - crossfade_frames as f64;
    let in_crossfade = crossfade_frames > 0
        && if region.reverse {
            position < (loop_settings.start_frame + crossfade_frames as u64) as f64
        } else {
            position >= fade_start
        };
    if !in_crossfade {
        return sample(position);
    }
    let fade_position = if region.reverse {
        (loop_settings.start_frame + crossfade_frames as u64 - 1) as f64 - position
    } else {
        position - fade_start
    };
    let head_position = if region.reverse {
        (loop_settings.end_frame - 1) as f64 - fade_position
    } else {
        loop_settings.start_frame as f64 + fade_position
    };
    let head = sample(head_position);
    let tail = sample(position);
    let weight = ((fade_position + 1.0) / crossfade_frames as f64).min(1.0) as f32;
    tail * (1.0 - weight) + head * weight
}

fn advance_sample_loop(
    position: &mut f64,
    region: &SampleRegion,
    loop_settings: &SampleLoop,
    crossfade_frames: usize,
) {
    if region.reverse && *position < loop_settings.start_frame as f64 {
        let wrap_length =
            (loop_settings.end_frame - loop_settings.start_frame - crossfade_frames as u64) as f64;
        *position = loop_settings.start_frame as f64
            + (*position - loop_settings.start_frame as f64).rem_euclid(wrap_length);
    } else if !region.reverse && *position >= loop_settings.end_frame as f64 {
        let wrap_start = (loop_settings.start_frame + crossfade_frames as u64) as f64;
        let wrap_length = loop_settings.end_frame as f64 - wrap_start;
        *position =
            wrap_start + (*position - loop_settings.end_frame as f64).rem_euclid(wrap_length);
    }
}

fn next_sample_selection_random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared signal kernel borrows independent prepared and reference state fields"
)]
pub(super) fn process_sample_map_player_state(
    zones: &[crate::compiled_patch::CompiledSampleZone],
    key_candidates: &crate::compiled_patch::SampleMapKeyLookup,
    selection_mode: SampleSelectionMode,
    reject_new_while_active: bool,
    round_robin_counters: &mut [usize],
    rng_state: &mut u64,
    queued_choices: Option<&[Option<usize>]>,
    selected_zone: &mut Option<usize>,
    selected_note: &mut Option<u8>,
    selected_pitch_ratio: &mut f64,
    position: &mut f64,
    active: &mut bool,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let mut choice_cursor = 0;
    for frame in 0..context.frames() {
        for event in events {
            if event.frame_offset as usize != frame {
                continue;
            }
            if let ScriptEvent::NoteOff { note } = event.event {
                if *selected_note == Some(note)
                    && selected_zone.is_some_and(|index| {
                        zones[index].region.mapped_playback_mode() != "one_shot"
                    })
                {
                    *active = false;
                    *selected_note = None;
                }
                continue;
            }
            if let ScriptEvent::NoteOn { note, velocity } = event.event {
                if reject_new_while_active && *active {
                    choice_cursor += 1;
                    continue;
                }
                let chosen = queued_choices
                    .and_then(|choices| choices.get(choice_cursor).copied())
                    .unwrap_or_else(|| {
                        select_sample_map_zone(
                            zones,
                            crate::compiled_patch::sample_map_candidates_for_note(
                                key_candidates,
                                note,
                            ),
                            selection_mode,
                            round_robin_counters,
                            rng_state,
                            velocity,
                        )
                    });
                choice_cursor += 1;
                if let Some(index) = chosen {
                    let variation = context.input_sample(4, frame, 0.0)
                        + sample_map_group_control(context, &zones[index], frame, 4, 0.0);
                    let index = sample_zone_with_variation(
                        zones,
                        crate::compiled_patch::sample_map_candidates_for_note(key_candidates, note),
                        index,
                        velocity,
                        variation,
                    );
                    *selected_zone = Some(index);
                    *selected_note = Some(note);
                    let region = &zones[index].region;
                    let root_ratio = region.root_note.map_or(1.0, |root| {
                        2.0_f32.powf((f32::from(note) - f32::from(root)) / 12.0)
                    });
                    *selected_pitch_ratio = f64::from(zones[index].pitch_ratio * root_ratio)
                        * zones[index].playback_rate_scale;
                    let start_offset = context.input_sample(1, frame, 0.0)
                        + sample_map_group_control(context, &zones[index], frame, 1, 0.0);
                    let start_offset = if start_offset.is_finite() {
                        start_offset.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let frame_offset = f64::from(start_offset)
                        * (region.end_frame - region.start_frame - 1) as f64;
                    *position = if region.reverse {
                        (region.end_frame - 1) as f64 - frame_offset
                    } else {
                        region.start_frame as f64 + frame_offset
                    };
                    *active = true;
                }
            }
        }
        let (left, right, has_stereo) = if *active {
            let zone = &zones[selected_zone.expect("active map player has a selected zone")];
            let region = &zone.region;
            if *position >= region.start_frame as f64 && *position < region.end_frame as f64 {
                let loop_settings = (region.mapped_playback_mode() == "looped")
                    .then_some(region.loop_settings.as_ref())
                    .flatten();
                let crossfade_frames = loop_settings.map_or(0, |settings| {
                    let requested = settings.crossfade_ms.unwrap_or(0.0)
                        * f64::from(zone.sample.sample_rate_hz())
                        / 1000.0;
                    (requested.round() as usize)
                        .min(((settings.end_frame - settings.start_frame) / 2) as usize)
                });
                let left_sample = sample_loop_interpolated(
                    *position,
                    region,
                    loop_settings,
                    crossfade_frames,
                    |cursor| {
                        sample_interpolated(
                            zone.sample.frames(),
                            cursor,
                            region,
                            loop_settings,
                            SampleInterpolation::Linear,
                        )
                    },
                );
                let right_frames = zone.sample.channel_frames(1);
                let right_sample = right_frames.map_or(left_sample, |frames| {
                    sample_loop_interpolated(
                        *position,
                        region,
                        loop_settings,
                        crossfade_frames,
                        |cursor| {
                            sample_interpolated(
                                frames,
                                cursor,
                                region,
                                loop_settings,
                                SampleInterpolation::Linear,
                            )
                        },
                    )
                });
                let boundary_gain = sample_region_boundary_gain(
                    region,
                    *position,
                    zone.fade_in_frames,
                    zone.fade_out_frames,
                );
                let level = context.input_sample(2, frame, 1.0)
                    * sample_map_group_control(context, zone, frame, 2, 1.0);
                let level = if level.is_finite() {
                    level.clamp(0.0, 4.0)
                } else {
                    1.0
                };
                let gain = boundary_gain * zone.gain * level;
                let musical_pitch = context.input_sample(0, frame, 1.0)
                    * sample_map_group_control(context, zone, frame, 0, 1.0);
                let musical_pitch = if musical_pitch.is_finite() {
                    musical_pitch.clamp(0.125, 8.0)
                } else {
                    1.0
                };
                let ratio = f64::from(musical_pitch) * *selected_pitch_ratio;
                *position += if region.reverse { -ratio } else { ratio };
                if let Some(settings) = loop_settings {
                    advance_sample_loop(position, region, settings, crossfade_frames);
                } else if *position < region.start_frame as f64
                    || *position >= region.end_frame as f64
                {
                    *active = false;
                }
                (
                    left_sample * gain,
                    right_sample * gain,
                    right_frames.is_some(),
                )
            } else {
                *active = false;
                (0.0, 0.0, false)
            }
        } else {
            (0.0, 0.0, false)
        };
        if !*active {
            *selected_note = None;
        }
        let live_pan = context.input_sample(3, frame, 0.0)
            + selected_zone.map_or(0.0, |index| {
                sample_map_group_control(context, &zones[index], frame, 3, 0.0)
            });
        let live_pan = if live_pan.is_finite() {
            live_pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let pan = (selected_zone.map_or(0.0, |index| zones[index].pan) + live_pan).clamp(-1.0, 1.0);
        for channel in 0..context.output_count() {
            let output = if context.output_count() == 2 {
                match channel {
                    0 => left * (1.0 - pan.max(0.0)),
                    _ => right * (1.0 + pan.min(0.0)),
                }
            } else if has_stereo {
                (left + right) * 0.5
            } else {
                left
            };
            context
                .set_output_sample(channel, frame, output)
                .expect("sample map output channel is prepared");
        }
    }
}

fn sample_map_group_control(
    context: &ProcessContext<'_>,
    zone: &crate::compiled_patch::CompiledSampleZone,
    frame: usize,
    control: usize,
    default: f32,
) -> f32 {
    zone.control_group.map_or(default, |group| {
        let width = crate::builtins::module_types::SAMPLE_MAP_CONTROLS_PER_GROUP;
        context.input_sample(width * (1 + group) + control, frame, default)
    })
}

fn sample_zone_with_variation(
    zones: &[crate::compiled_patch::CompiledSampleZone],
    key_candidates: &[usize],
    selected: usize,
    velocity: u8,
    variation: f32,
) -> usize {
    if !variation.is_finite() || variation <= 0.0 {
        return selected;
    }
    let chosen = &zones[selected];
    let eligible = |zone: &crate::compiled_patch::CompiledSampleZone| {
        zone.round_robin_group == chosen.round_robin_group
            && zone.choke_group == chosen.choke_group
            && zone.control_group == chosen.control_group
            && (zone.velocity_range[0]..=zone.velocity_range[1]).contains(&velocity)
    };
    let count = key_candidates
        .iter()
        .filter(|index| eligible(&zones[**index]))
        .count();
    if count <= 1 {
        return selected;
    }
    let current = key_candidates
        .iter()
        .take_while(|index| **index != selected)
        .filter(|index| eligible(&zones[**index]))
        .count();
    let offset = (variation.clamp(0.0, 1.0) * (count - 1) as f32).round() as usize;
    key_candidates
        .iter()
        .copied()
        .filter(|index| eligible(&zones[*index]))
        .nth((current + offset) % count)
        .unwrap_or(selected)
}

pub(super) fn select_sample_map_zone(
    zones: &[crate::compiled_patch::CompiledSampleZone],
    key_candidates: &[usize],
    selection_mode: SampleSelectionMode,
    round_robin_counters: &mut [usize],
    rng_state: &mut u64,
    velocity: u8,
) -> Option<usize> {
    let matches = |index: usize| {
        velocity >= zones[index].velocity_range[0] && velocity <= zones[index].velocity_range[1]
    };
    let first = *key_candidates.iter().find(|index| matches(**index))?;
    if selection_mode == SampleSelectionMode::RandomWeighted {
        let total_weight = key_candidates
            .iter()
            .copied()
            .filter(|index| matches(*index))
            .map(|index| u64::from(zones[index].weight))
            .sum::<u64>();
        let mut ticket = next_sample_selection_random(rng_state) % total_weight;
        return key_candidates
            .iter()
            .copied()
            .filter(|index| matches(*index))
            .find(|index| {
                if ticket < u64::from(zones[*index].weight) {
                    true
                } else {
                    ticket -= u64::from(zones[*index].weight);
                    false
                }
            });
    }
    if selection_mode == SampleSelectionMode::RoundRobin
        && let Some(group) = zones[first].round_robin_group
    {
        let count = key_candidates
            .iter()
            .filter(|index| matches(**index) && zones[**index].round_robin_group == Some(group))
            .count();
        let turn = round_robin_counters[group] % count;
        round_robin_counters[group] = round_robin_counters[group].wrapping_add(1);
        return key_candidates
            .iter()
            .copied()
            .filter(|index| matches(*index) && zones[*index].round_robin_group == Some(group))
            .nth(turn);
    }
    Some(first)
}

#[cfg(test)]
pub(super) fn process_sample_map_player(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let PerModuleState::SampleMapPlayer {
        zones,
        key_candidates,
        selection_mode,
        reject_new_while_active,
        round_robin_counters,
        rng_state,
        selected_zone,
        selected_note,
        selected_pitch_ratio,
        position,
        active,
        ..
    } = state
    else {
        unreachable!()
    };
    process_sample_map_player_state(
        zones,
        key_candidates,
        *selection_mode,
        *reject_new_while_active,
        round_robin_counters,
        rng_state,
        None,
        selected_zone,
        selected_note,
        selected_pitch_ratio,
        position,
        active,
        context,
        events,
    );
}

#[cfg(test)]
pub(super) fn process_sample_player(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
    gate_events: &[BlockEvent],
) {
    let PerModuleState::SamplePlayer {
        sample,
        region,
        mode,
        interpolation,
        playback_rate_scale,
        position,
        active,
    } = state
    else {
        unreachable!()
    };
    process_sample_player_state(
        sample,
        region,
        mode,
        *interpolation,
        *playback_rate_scale,
        position,
        active,
        context,
        events,
        gate_events,
    );
}

#[cfg(test)]
pub(super) fn process_sample_slicer(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let PerModuleState::SampleSlicer {
        sample,
        slices,
        playback_rate_scale,
        selected_slice,
        position,
        active,
    } = state
    else {
        unreachable!()
    };
    process_sample_slicer_state(
        sample,
        slices,
        *playback_rate_scale,
        selected_slice,
        position,
        active,
        context,
        events,
    );
}

#[cfg(test)]
pub(super) fn process_note_to_rate(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let PerModuleState::NoteToRate { rate } = state else {
        unreachable!()
    };
    process_note_to_rate_state(rate, context, events);
}

pub(super) fn process_note_to_rate_state(
    rate: &mut f32,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    for frame in 0..context.frames() {
        for event in events {
            if event.frame_offset as usize == frame
                && let ScriptEvent::NoteOn { note, .. } = &event.event
            {
                *rate = 2.0f32.powf((f32::from(*note) - 60.0) / 12.0);
            }
        }
        context
            .set_output_sample(0, frame, *rate)
            .expect("note-to-rate output is present in a supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_note_to_control(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
    gate_output: &mut BoundedEventQueue,
) {
    let PerModuleState::NoteToControl {
        gate_active,
        current_note,
        current_velocity,
        current_frequency,
        current_pitch_ratio,
        current_slide,
    } = state
    else {
        unreachable!()
    };
    process_note_to_control_state(
        gate_active,
        current_note,
        current_velocity,
        current_frequency,
        current_pitch_ratio,
        current_slide,
        context,
        events,
        gate_output,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared signal kernel borrows independent prepared and reference state fields"
)]
pub(super) fn process_note_to_control_state(
    gate_active: &mut bool,
    current_note: &mut Option<u8>,
    current_velocity: &mut f32,
    current_frequency: &mut f32,
    current_pitch_ratio: &mut f32,
    current_slide: &mut bool,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
    gate_output: &mut BoundedEventQueue,
) {
    for frame in 0..context.frames() {
        for event in events {
            if event.frame_offset as usize != frame {
                continue;
            }
            match &event.event {
                ScriptEvent::NoteOn { note, velocity } => {
                    let frequency = super::processing::midi_note_to_freq(*note);
                    *current_slide = *gate_active;
                    if !*gate_active {
                        *gate_active = true;
                        let _ = gate_output.push_at(event.event.clone(), event.frame_offset);
                    }
                    *current_note = Some(*note);
                    *current_velocity = f32::from(*velocity) / 127.0;
                    *current_frequency = frequency;
                    *current_pitch_ratio = frequency / OSCILLATOR_BASE_HZ;
                }
                ScriptEvent::NoteOff { note } if *current_note == Some(*note) => {
                    *gate_active = false;
                    *current_note = None;
                    *current_slide = false;
                    let _ = gate_output.push_at(event.event.clone(), event.frame_offset);
                }
                ScriptEvent::NoteOff { .. } => {}
            }
        }
        for (channel, value) in [
            *current_frequency,
            *current_pitch_ratio,
            *current_velocity,
            if *current_slide { 1.0 } else { 0.0 },
        ]
        .into_iter()
        .enumerate()
        {
            context
                .set_output_sample(channel, frame, value)
                .expect("note_to_control output buffer is present in a supported arena step");
        }
    }
}

pub(super) fn process_impulse(context: &mut ProcessContext<'_>, events: &[BlockEvent]) {
    for frame in 0..context.frames() {
        let triggered = events
            .iter()
            .any(|event| event.frame_offset as usize == frame);
        for channel in 0..context.output_count() {
            context
                .set_output_sample(channel, frame, if triggered { 1.0 } else { 0.0 })
                .expect("impulse output is present in a supported arena step");
        }
    }
}

#[cfg(test)]
pub(super) fn process_decay(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    let PerModuleState::Decay {
        level,
        triggered,
        elapsed_frames,
        sample_rate,
        curve,
    } = state
    else {
        unreachable!()
    };
    process_decay_state(
        level,
        triggered,
        elapsed_frames,
        *sample_rate,
        *curve,
        context,
        events,
    );
}

pub(super) fn process_decay_state(
    level: &mut f32,
    triggered: &mut bool,
    elapsed_frames: &mut u64,
    sample_rate: f32,
    curve: DecayCurve,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
) {
    for frame in 0..context.frames() {
        for event in events {
            if event.frame_offset as usize == frame
                && matches!(event.event, ScriptEvent::NoteOn { .. })
            {
                *level = 1.0;
                *triggered = true;
                *elapsed_frames = 0;
            }
        }
        if *triggered {
            let time_ms = context.input_sample(0, frame, 100.0);
            let decay_frames = (sample_rate * time_ms / 1000.0).max(1.0);
            let t = *elapsed_frames as f32 / decay_frames;
            *level = match &curve {
                DecayCurve::Linear => (1.0 - t).max(0.0),
                DecayCurve::Exponential => (-4.0 * t).exp(),
            };
            *elapsed_frames += 1;
            if *level <= 0.0 {
                *level = 0.0;
                *triggered = false;
            }
        }
        context
            .set_output_sample(0, frame, *level)
            .expect("decay output is present in a supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_spectral_processor(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
) {
    let PerModuleState::SpectralProcessor { processor } = state else {
        unreachable!()
    };
    process_spectral_processor_state(processor, context);
}

pub(super) fn process_spectral_processor_state(
    processor: &mut crate::spectral::SpectralProcessor,
    context: &mut ProcessContext<'_>,
) {
    for frame in 0..context.frames() {
        let audio = context.input_sample(0, frame, 0.0);
        let threshold_db =
            context.input_sample(1, frame, SPECTRAL_DEFAULT_THRESHOLD_DB as f32) as f64;
        let mix = context.input_sample(2, frame, 1.0);
        processor.set_threshold(threshold_db);
        let processed = processor.process(audio);
        context
            .set_output_sample(0, frame, processed * mix + processor.dry() * (1.0 - mix))
            .expect("spectral output is present in a supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_oscillator(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let (phase, sample_rate, waveform) = match state {
        PerModuleState::Oscillator {
            phase,
            sample_rate,
            waveform,
        } => (phase, *sample_rate, *waveform),
        _ => unreachable!(),
    };
    process_oscillator_state(phase, sample_rate, waveform, context);
}

pub(super) fn process_oscillator_state(
    phase: &mut f32,
    sample_rate: f32,
    waveform: crate::oscillator::Waveform,
    context: &mut ProcessContext<'_>,
) {
    for frame in 0..context.frames() {
        let pitch_ratio = context.input_sample(0, frame, 1.0);
        let output = waveform.sample(*phase);
        let freq = OSCILLATOR_BASE_HZ * pitch_ratio;
        let phase_inc = freq / sample_rate;
        *phase += phase_inc;
        if *phase >= 1.0 {
            *phase -= 1.0;
        }
        for channel in 0..context.output_count() {
            context
                .set_output_sample(channel, frame, output)
                .expect("oscillator output buffer should be available in supported arena step");
        }
    }
}

#[cfg(test)]
pub(super) fn process_lfo(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let PerModuleState::Lfo { phase, sample_rate } = state else {
        unreachable!()
    };
    process_lfo_state(phase, *sample_rate, context);
}

pub(super) fn process_lfo_state(
    phase: &mut f32,
    sample_rate: f32,
    context: &mut ProcessContext<'_>,
) {
    for frame in 0..context.frames() {
        let rate = context.input_sample(0, frame, 1.0).max(0.0);
        let value = 0.5 + 0.5 * (*phase * std::f32::consts::TAU).sin();
        context
            .set_output_sample(0, frame, value)
            .expect("LFO output is present in a supported arena step");
        *phase = (*phase + rate / sample_rate).rem_euclid(1.0);
    }
}

#[cfg(test)]
pub(super) fn process_slew(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let PerModuleState::Slew {
        current,
        sample_rate,
    } = state
    else {
        unreachable!()
    };
    process_slew_state(current, *sample_rate, context);
}

pub(super) fn process_slew_state(
    current: &mut f32,
    sample_rate: f32,
    context: &mut ProcessContext<'_>,
) {
    for frame in 0..context.frames() {
        let target = context.input_sample(0, frame, 0.0);
        let glide = context.input_sample(1, frame, 0.0);
        let time_ms = context.input_sample(2, frame, 60.0);
        let value = super::processing::slew_step(current, sample_rate, target, glide, time_ms);
        context
            .set_output_sample(0, frame, value)
            .expect("slew output is present in a supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_dynamics(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    sidechain_connected: bool,
) {
    let PerModuleState::DynamicsProcessor { processors, .. } = state else {
        unreachable!()
    };
    process_dynamics_processors(processors, context, sidechain_connected);
}

pub(super) fn process_dynamics_processors(
    processors: &mut [crate::dynamics_processor::DynamicsProcessor],
    context: &mut ProcessContext<'_>,
    sidechain_connected: bool,
) {
    let channels = context.output_count();
    for frame in 0..context.frames() {
        let sidechain = context.input_sample(channels, frame, 0.0);
        let sidechain = super::processing::sidechain_level(sidechain, sidechain_connected);
        let controls = [
            context.input_sample(channels + 1, frame, 0.3),
            context.input_sample(channels + 2, frame, 0.05),
            context.input_sample(channels + 3, frame, 0.077),
            context.input_sample(channels + 4, frame, 0.05),
            context.input_sample(channels + 5, frame, 0.1),
            context.input_sample(channels + 6, frame, 0.0),
            context.input_sample(channels + 7, frame, 0.0),
            context.input_sample(channels + 8, frame, 0.5),
            context.input_sample(channels + 9, frame, 0.5),
        ];
        for (channel, processor) in processors.iter_mut().enumerate() {
            let audio = context.input_sample(channel, frame, 0.0);
            let value = super::processing::dynamics_sample(processor, audio, sidechain, controls);
            context
                .set_output_sample(channel, frame, value)
                .expect("dynamics output is present in a supported arena step");
        }
    }
}

pub(super) fn process_gain(context: &mut ProcessContext<'_>) {
    let channels = context.output_count();
    let gain_is_multichannel = context.input_count() >= channels * 2;
    for channel in 0..channels {
        let gain_input = if gain_is_multichannel {
            channels + channel
        } else {
            channels
        };
        context
            .write_output_from_two_inputs(channel, channel, gain_input, |audio, gain| audio * gain)
            .expect("gain channel buffers should be available in supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_adsr(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
    block_start_frame: u64,
) {
    let PerModuleState::Adsr {
        level,
        gate_active,
        release_start_frame,
        release_start_level,
        sample_rate,
    } = state
    else {
        unreachable!()
    };
    process_adsr_state(
        level,
        gate_active,
        release_start_frame,
        release_start_level,
        *sample_rate,
        context,
        events,
        block_start_frame,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "Shared signal kernel borrows independent prepared and reference state fields"
)]
pub(super) fn process_adsr_state(
    level: &mut f32,
    gate_active: &mut bool,
    release_start_frame: &mut u64,
    release_start_level: &mut f32,
    sample_rate: f32,
    context: &mut ProcessContext<'_>,
    events: &[BlockEvent],
    block_start_frame: u64,
) {
    let mut final_level = *level;

    for frame in 0..context.frames() {
        let absolute_frame = block_start_frame + frame as u64;
        for event in events {
            if event.frame_offset as usize == frame {
                match &event.event {
                    ScriptEvent::NoteOn { .. } => {
                        *gate_active = true;
                        *release_start_frame = absolute_frame;
                    }
                    ScriptEvent::NoteOff { .. } => {
                        *gate_active = false;
                        *release_start_frame = absolute_frame;
                        *release_start_level = final_level;
                    }
                }
            }
        }

        let stage_frames = |port: usize, default_ms: f64| {
            super::processing::adsr_stage_frames(
                sample_rate,
                context.input_sample(port, frame, default_ms as f32),
            )
        };
        let attack_frames = stage_frames(0, ADSR_ATTACK_DEFAULT_MS);
        let decay_frames = stage_frames(1, ADSR_DECAY_DEFAULT_MS);
        let sustain = context
            .input_sample(2, frame, ADSR_SUSTAIN_DEFAULT as f32)
            .clamp(0.0, 1.0);
        let release_frames = stage_frames(3, ADSR_RELEASE_DEFAULT_MS);

        final_level = if *gate_active {
            let lifetime = absolute_frame - *release_start_frame;
            if lifetime < attack_frames {
                lifetime as f32 / attack_frames as f32
            } else if lifetime < attack_frames + decay_frames {
                let progress = (lifetime - attack_frames) as f32 / decay_frames as f32;
                1.0 - (1.0 - sustain) * progress
            } else {
                sustain
            }
        } else {
            super::processing::adsr_release_level(
                *release_start_level,
                absolute_frame - *release_start_frame,
                release_frames,
            )
        };
        context
            .set_output_sample(0, frame, final_level)
            .expect("ADSR output buffer should be available in supported arena step");
    }
    *level = final_level;
}

#[cfg(test)]
pub(super) fn process_envelope_follower(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
) {
    let (detector, mode) = match state {
        PerModuleState::EnvelopeFollower { detector, mode } => (detector, *mode),
        _ => unreachable!(),
    };
    process_envelope_follower_state(detector, mode, context);
}

pub(super) fn process_envelope_follower_state(
    detector: &mut crate::envelope_follower::EnvelopeFollower,
    mode: crate::envelope_follower::DetectionMode,
    context: &mut ProcessContext<'_>,
) {
    detector.set_mode(mode);
    for frame in 0..context.frames() {
        let attack_ms = context.input_sample(1, frame, 5.0).max(0.0) as f64;
        let release_ms = context.input_sample(2, frame, 50.0).max(0.0) as f64;
        detector.set_params(attack_ms, release_ms);

        let envelope = detector.process(context.input_sample(0, frame, 0.0) as f64) as f32;
        let shaped = if context.input_sample(5, frame, 0.0) > 0.5 {
            1.0 - envelope
        } else {
            envelope
        };
        let amount = context.input_sample(3, frame, 1.0);
        let offset = context.input_sample(4, frame, 0.0);

        context
            .set_output_sample(
                0,
                frame,
                finite_or_zero(shaped * amount + offset).clamp(0.0, 1.0),
            )
            .expect("envelope follower output buffer should be available in supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_curve_mapper(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let mapper = match state {
        PerModuleState::CurveMapper { mapper } => mapper,
        _ => unreachable!(),
    };
    process_curve_mapper_state(mapper, context);
}

pub(super) fn process_curve_mapper_state(
    mapper: &mut crate::curve_mapper::CurveMapper,
    context: &mut ProcessContext<'_>,
) {
    for frame in 0..context.frames() {
        let output = mapper.process(
            context.input_sample(0, frame, 0.0),
            context.input_sample(1, frame, 1.0),
            context.input_sample(2, frame, 0.0),
            context.input_sample(3, frame, 1.0),
            context.input_sample(4, frame, 0.0),
        );

        context
            .set_output_sample(0, frame, output)
            .expect("curve mapper output buffer should be available in supported arena step");
    }
}

#[cfg(test)]
pub(super) fn process_filter(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let (filters, sample_rate) = match state {
        PerModuleState::Filter {
            filters,
            sample_rate,
        } => (filters, *sample_rate),
        _ => unreachable!(),
    };
    process_filter_states(filters, sample_rate, context);
}

pub(super) fn process_filter_states(
    filters: &mut [Box<dyn crate::filter::FilterAlgorithm>],
    sample_rate: f64,
    context: &mut ProcessContext<'_>,
) {
    let channels = filters.len();
    for (channel, filter) in filters.iter_mut().enumerate() {
        for frame in 0..context.frames() {
            let finite_input = |port: usize, default: f32| {
                super::processing::finite_or(context.input_sample(port, frame, default), default)
            };
            filter.set_cutoff_control(
                finite_input(channels, FILTER_CUTOFF_DEFAULT as f32),
                sample_rate,
            );
            filter
                .set_resonance_control(finite_input(channels + 1, FILTER_RESONANCE_DEFAULT as f32));
            filter.set_gain_db(
                finite_input(channels + 2, FILTER_GAIN_DEFAULT as f32) as f64 * 48.0 - 24.0,
            );
            filter.set_bass_compensation(finite_input(
                channels + 3,
                FILTER_BASS_COMPENSATION_DEFAULT as f32,
            ));
            filter.set_drive(finite_input(channels + 4, FILTER_DRIVE_DEFAULT as f32));

            let output = filter.process(finite_input(channel, 0.0));
            context
                .set_output_sample(channel, frame, output)
                .expect("filter output channel should be available in supported arena step");
        }
    }
}

pub(super) fn process_saturator(context: &mut ProcessContext<'_>) {
    let channels = context.output_count();
    for channel in 0..channels {
        for frame in 0..context.frames() {
            let drive_db = lerp(
                0.0,
                48.0,
                context.input_sample(channels, frame, SATURATOR_DRIVE_DEFAULT as f32),
            );
            let bias = lerp(
                -1.0,
                1.0,
                context.input_sample(channels + 1, frame, SATURATOR_BIAS_DEFAULT as f32),
            );
            let curve_select =
                context.input_sample(channels + 2, frame, SATURATOR_CURVE_SELECT_DEFAULT as f32);
            let curve_index = (curve_select * 4.0).round().clamp(0.0, 4.0) as usize;
            let sample = Saturator::process_builtin(
                context.input_sample(channel, frame, 0.0) as f64,
                drive_db as f64,
                bias as f64,
                curve_index,
            ) as f32;
            context
                .set_output_sample(channel, frame, sample)
                .expect("saturator output channel should be available");
        }
    }
}

pub(super) fn process_control_to_audio(context: &mut ProcessContext<'_>) {
    for channel in 0..context.output_count() {
        context
            .write_output_from_input(
                channel,
                channel.min(context.input_count().saturating_sub(1)),
                |sample| sample,
            )
            .expect("promotion channel buffers should be available");
    }
}

#[cfg(test)]
pub(super) fn process_compensation_delay(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
) {
    let PerModuleState::CompensationDelay { samples, positions } = state else {
        unreachable!()
    };
    process_compensation_delay_states(samples, positions, context);
}

pub(super) fn process_compensation_delay_states(
    samples: &mut [Box<[f32]>],
    positions: &mut [usize],
    context: &mut ProcessContext<'_>,
) {
    for channel in 0..context.output_count() {
        for frame in 0..context.frames() {
            let position = positions[channel];
            let output = samples[channel][position];
            samples[channel][position] = context.input_sample(channel, frame, 0.0);
            positions[channel] = (position + 1) % samples[channel].len();
            context.set_output_sample(channel, frame, output).unwrap();
        }
    }
}

#[cfg(test)]
pub(super) fn emit_feedback_delay(state: &PerModuleState, context: &mut ProcessContext<'_>) {
    let PerModuleState::FeedbackDelay { samples, position } = state else {
        unreachable!()
    };
    emit_feedback_delay_parts(samples, *position, context);
}

/// Emit the prior samples before the forward schedule evaluates the feedback
/// tap. `delay_samples` is at least the prepared block size, so the tap can be
/// captured after the schedule without changing any sample emitted here.
pub(super) fn emit_feedback_delay_parts(
    samples: &[Box<[f32]>],
    position: usize,
    context: &mut ProcessContext<'_>,
) {
    for (channel, ring) in samples.iter().enumerate() {
        for frame in 0..context.frames() {
            context
                .set_output_sample(channel, frame, ring[(position + frame) % ring.len()])
                .expect("feedback output channel should be available");
        }
    }
}

/// Capture the just-computed feedback tap after all forward nodes have run.
pub(super) fn capture_feedback_delay_parts(
    samples: &mut [Box<[f32]>],
    position: &mut usize,
    context: &ProcessContext<'_>,
) {
    let start = *position;
    for (channel, ring) in samples.iter_mut().enumerate() {
        for frame in 0..context.frames() {
            ring[(start + frame) % ring.len()] = context.input_sample(channel, frame, 0.0);
        }
    }
    *position = (start + context.frames()) % samples[0].len();
}

#[cfg(test)]
pub(super) fn process_convolution(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let PerModuleState::Convolution { processors } = state else {
        unreachable!()
    };
    process_convolution_processors(processors, context);
}

pub(super) fn process_convolution_processors(
    processors: &mut [crate::convolution::Convolution],
    context: &mut ProcessContext<'_>,
) {
    let channels = processors.len();
    for (channel, processor) in processors.iter_mut().enumerate() {
        for frame in 0..context.frames() {
            processor.set_wet(context.input_sample(channels, frame, 1.0).clamp(0.0, 1.0));
            let output = processor.process(context.input_sample(channel, frame, 0.0));
            context.set_output_sample(channel, frame, output).unwrap();
        }
    }
}

#[cfg(test)]
pub(super) fn process_frequency_splitter(
    state: &mut PerModuleState,
    context: &mut ProcessContext<'_>,
) {
    let PerModuleState::FrequencySplitter {
        filters,
        sample_rate,
    } = state
    else {
        unreachable!()
    };
    process_frequency_splitter_states(filters, *sample_rate, context);
}

pub(super) fn process_frequency_splitter_states(
    filters: &mut [(
        crate::crossover::LinkwitzRiley4,
        crate::crossover::LinkwitzRiley4,
    )],
    sample_rate: f64,
    context: &mut ProcessContext<'_>,
) {
    let channels = filters.len();
    for (channel, (first, second)) in filters.iter_mut().enumerate() {
        for frame in 0..context.frames() {
            let hz = (context.input_sample(channels, frame, 0.2) as f64 * 16000.0 + 40.0)
                .clamp(40.0, 20000.0);
            let norm = (hz / sample_rate).clamp(0.0, 0.49);
            first.set_crossover(norm);
            second.set_crossover((norm * 4.0).clamp(0.0, 0.49));
            let (low, rest) = first.process(context.input_sample(channel, frame, 0.0));
            let (mid, high) = second.process(rest);
            context.set_output_sample(channel, frame, low).unwrap();
            context
                .set_output_sample(channels + channel, frame, mid)
                .unwrap();
            context
                .set_output_sample(channels * 2 + channel, frame, high)
                .unwrap();
        }
    }
}

#[cfg(test)]
pub(super) fn process_echo(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let PerModuleState::Echo { processor, .. } = state else {
        unreachable!()
    };
    process_echo_state(processor, context);
}

pub(super) fn process_echo_state(
    processor: &mut crate::echo::Echo,
    context: &mut ProcessContext<'_>,
) {
    let channels = context.output_count();
    let time_left_input = channels;
    let time_right_input = time_left_input + 1;
    let feedback_input = time_right_input + 1;
    let damping_input = feedback_input + 1;
    let wet_input = damping_input + 1;
    let dry_input = wet_input + 1;
    let ping_pong_input = dry_input + 2;

    for frame in 0..context.frames() {
        let damping_norm = context.input_sample(damping_input, frame, 0.5);
        processor.set_feedback(context.input_sample(feedback_input, frame, 0.5));
        processor.set_damping_cutoff((20.0 * 1000.0_f32.powf(damping_norm)) as f64);
        processor.set_wet_dry(
            context.input_sample(wet_input, frame, 0.7),
            context.input_sample(dry_input, frame, 0.5),
        );
        processor.set_delay_ms(
            lerp(
                1.0,
                2000.0,
                context.input_sample(time_left_input, frame, 0.5),
            ) as f64,
            lerp(
                1.0,
                2000.0,
                context.input_sample(time_right_input, frame, 0.5),
            ) as f64,
        );
        processor.set_ping_pong(context.input_sample(ping_pong_input, frame, 0.0) > 0.5);

        let left_input = context.input_sample(0, frame, 0.0);
        let right_input = if channels == STEREO_CHANNELS {
            context.input_sample(1, frame, 0.0)
        } else {
            left_input
        };
        let (left, right) = processor.process(left_input, right_input);
        context.set_output_sample(0, frame, left).unwrap();
        if channels == STEREO_CHANNELS {
            context.set_output_sample(1, frame, right).unwrap();
        }
    }
}

#[cfg(test)]
pub(super) fn process_reverb(state: &mut PerModuleState, context: &mut ProcessContext<'_>) {
    let PerModuleState::Reverb { processor, .. } = state else {
        unreachable!()
    };
    process_reverb_state(processor, context);
}

pub(super) fn process_reverb_state(
    processor: &mut crate::reverb::Reverb,
    context: &mut ProcessContext<'_>,
) {
    let channels = context.output_count();
    let decay_input = channels;
    let room_size_input = decay_input + 1;
    let pre_delay_input = room_size_input + 1;
    let damping_input = pre_delay_input + 1;
    let diffusion_input = damping_input + 1;
    let stereo_width_input = diffusion_input + 1;
    let wet_input = stereo_width_input + 1;
    let dry_input = wet_input + 1;

    for frame in 0..context.frames() {
        let damping_norm = context.input_sample(damping_input, frame, 0.5);
        processor
            .set_decay_time(lerp(0.1, 10.0, context.input_sample(decay_input, frame, 0.5)) as f64);
        processor.set_room_size(context.input_sample(room_size_input, frame, 0.5));
        processor.set_pre_delay(lerp(
            0.0,
            250.0,
            context.input_sample(pre_delay_input, frame, 0.0),
        ) as f64);
        processor.set_damping((20.0 * 1000.0_f32.powf(damping_norm)) as f64);
        processor.set_diffusion(context.input_sample(diffusion_input, frame, 0.5));
        processor.set_stereo_width(context.input_sample(stereo_width_input, frame, 0.5));
        processor.set_wet_dry(
            context.input_sample(wet_input, frame, 0.7),
            context.input_sample(dry_input, frame, 0.5),
        );

        let left_input = context.input_sample(0, frame, 0.0);
        let right_input = if channels == STEREO_CHANNELS {
            context.input_sample(1, frame, 0.0)
        } else {
            left_input
        };
        let (left, right) = processor.process(left_input, right_input);
        context.set_output_sample(0, frame, left).unwrap();
        if channels == STEREO_CHANNELS {
            context.set_output_sample(1, frame, right).unwrap();
        }
    }
}

fn lerp(min: f32, max: f32, normalized: f32) -> f32 {
    min + (max - min) * normalized.clamp(0.0, 1.0)
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod sampler_tests {
    use super::super::audio_arena::AudioArena;
    use super::super::render_plan::{AudioBufferPlan, BufferId};
    use super::*;

    #[test]
    fn nonfinite_variation_keeps_the_authored_hit() {
        let zone = crate::compiled_patch::CompiledSampleZone {
            sample: crate::compiled_patch::SampleResourceHandle::new(
                crate::sample::LoadedSample::new(48_000, vec![0.5]),
            ),
            region: SampleRegion {
                id: "hit".to_string(),
                start_frame: 0,
                end_frame: 1,
                root_note: None,
                gain_db: None,
                pan: None,
                reverse: false,
                fade_in_ms: None,
                fade_out_ms: None,
                playback_mode: None,
                loop_settings: None,
            },
            key_range: [36, 36],
            velocity_range: [1, 127],
            round_robin_group: Some(0),
            choke_group: None,
            control_group: None,
            weight: 1,
            gain: 1.0,
            pan: 0.0,
            pitch_ratio: 1.0,
            playback_rate_scale: 1.0,
            fade_in_frames: 0,
            fade_out_frames: 0,
        };
        let zones = [zone.clone(), zone];
        for variation in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            assert_eq!(
                sample_zone_with_variation(&zones, &[0, 1], 0, 100, variation),
                0
            );
        }
        assert_eq!(sample_zone_with_variation(&zones, &[0, 1], 0, 100, 1.0), 1);
    }

    #[test]
    fn sampler_without_decoded_frames_clears_its_output_span() {
        let mut arena = AudioArena::new(AudioBufferPlan {
            buffer_count: 6,
            max_block_frames: 4,
            max_voices: 1,
        });
        arena.fill(BufferId(5), 4, 0.75);
        let inputs = [
            BufferId(0),
            BufferId(1),
            BufferId(2),
            BufferId(3),
            BufferId(4),
        ];
        let outputs = [BufferId(5)];
        let mut context = ProcessContext::new(&mut arena, &inputs, &outputs, 4);
        let mut state = PerModuleState::Sampler {
            sample: None,
            position: 0.0,
            active: false,
        };

        process_sampler(&mut state, &mut context, &[]);

        assert_eq!(arena.sample(BufferId(5), 0), 0.0);
        assert_eq!(arena.sample(BufferId(5), 3), 0.0);
    }

    #[test]
    fn sampler_downmixes_stereo_channels_on_arena_and_reference_paths() {
        let stereo_handle = crate::compiled_patch::SampleResourceHandle::new(
            crate::sample::LoadedSample::new_stereo(
                48_000,
                vec![0.5, 0.0, -0.25],
                vec![-0.125, 0.75, -0.75],
            ),
        );
        let expected = [0.1875, 0.375, -0.5];

        let mut arena = AudioArena::new(AudioBufferPlan {
            buffer_count: 6,
            max_block_frames: 3,
            max_voices: 1,
        });
        let inputs = [
            BufferId(0),
            BufferId(1),
            BufferId(2),
            BufferId(3),
            BufferId(4),
        ];
        let outputs = [BufferId(5)];
        arena.fill(BufferId(0), 3, 1.0);
        let mut context = ProcessContext::new(&mut arena, &inputs, &outputs, 3);
        let mut arena_state = PerModuleState::Sampler {
            sample: Some(stereo_handle.clone()),
            position: 0.0,
            active: true,
        };
        process_sampler(&mut arena_state, &mut context, &[]);
        assert_eq!(
            [
                arena.sample(BufferId(5), 0),
                arena.sample(BufferId(5), 1),
                arena.sample(BufferId(5), 2),
            ],
            expected
        );

        let mut ref_state = PerModuleState::Sampler {
            sample: Some(stereo_handle),
            position: 0.0,
            active: true,
        };
        let ref_out = super::super::processing::process_sampler(
            &mut ref_state,
            &[],
            &[1.0; 3],
            &[0.0; 3],
            &[0.0; 3],
            &[0.0; 3],
            &[0.0; 3],
            3,
        );
        assert_eq!(ref_out.audio[crate::graph::builtin_ports::AUDIO], expected);
    }
}
