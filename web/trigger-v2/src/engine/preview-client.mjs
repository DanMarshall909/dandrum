import { clamp, normalizedToPhysical, physicalToNormalized } from './metadata-format.mjs';
import { TriggerFaultError } from './v3-native-client.mjs';

const PARAMETER_SPECS = [
  {
    id: 'sampler.start_offset',
    name: 'Start',
    minValue: 0,
    maxValue: 100,
    physicalDefault: 0,
    valueType: 'float',
    unit: '%',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.end_offset',
    name: 'End',
    minValue: 0,
    maxValue: 100,
    physicalDefault: 100,
    valueType: 'float',
    unit: '%',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.pitch_semitones',
    name: 'Pitch',
    minValue: -24,
    maxValue: 24,
    physicalDefault: 0,
    valueType: 'float',
    unit: 'st',
    step: 0.1,
    updateTiming: 'realtime',
  },
  {
    id: 'sampler.loop_mode',
    name: 'Loop Mode',
    minValue: 0,
    maxValue: 2,
    physicalDefault: 0,
    valueType: 'enum',
    enumValues: ['Off', 'Forward', 'Ping-Pong'],
    unit: '',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.loop_start',
    name: 'Loop Start',
    minValue: 0,
    maxValue: 100,
    physicalDefault: 0,
    valueType: 'float',
    unit: '%',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.loop_end',
    name: 'Loop End',
    minValue: 0,
    maxValue: 100,
    physicalDefault: 100,
    valueType: 'float',
    unit: '%',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.loop_fade',
    name: 'Fade',
    minValue: 0,
    maxValue: 100,
    physicalDefault: 0,
    valueType: 'float',
    unit: '%',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.snap_zero_crossing',
    name: 'Zero-X',
    minValue: 0,
    maxValue: 1,
    physicalDefault: 0,
    valueType: 'bool',
    unit: '',
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.fade_in_ms',
    name: 'Fade In',
    minValue: 0,
    maxValue: 500,
    physicalDefault: 0,
    valueType: 'float',
    unit: 'ms',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.fade_out_ms',
    name: 'Fade Out',
    minValue: 0,
    maxValue: 500,
    physicalDefault: 0,
    valueType: 'float',
    unit: 'ms',
    step: 1,
    updateTiming: 'noteOn',
  },
  {
    id: 'sampler.level',
    name: 'Gain',
    minValue: -60,
    maxValue: 12,
    physicalDefault: 0,
    valueType: 'float',
    unit: 'dB',
    step: 0.5,
    updateTiming: 'realtime',
  },
  {
    id: 'sampler.pan',
    name: 'Pan',
    minValue: -100,
    maxValue: 100,
    physicalDefault: 0,
    valueType: 'float',
    unit: '%',
    step: 1,
    updateTiming: 'realtime',
  },
];

const LOOP_MODE_KEYS = ['off', 'forward', 'ping_pong'];

/** Find nearest sample index crossing zero within [minFrame, maxFrame] to prevent clicks/clipping. */
export function findNearestZeroCrossing(samples, targetFrame, minFrame, maxFrame, maxRadius = 2048) {
  if (!samples || samples.length < 2) return targetFrame;
  const lo = Math.max(0, Math.min(samples.length - 1, Math.round(minFrame)));
  const hi = Math.max(lo, Math.min(samples.length - 1, Math.round(maxFrame)));
  const center = clamp(Math.round(targetFrame), lo, hi);
  if (Math.abs(samples[center]) <= 1e-4) return center;

  const limit = Math.min(maxRadius, Math.max(center - lo, hi - center));
  const checkEdge = (idx) => {
    if (idx < lo || idx >= hi) return null;
    const a = samples[idx];
    const b = samples[idx + 1];
    if ((a <= 0 && b >= 0) || (a >= 0 && b <= 0)) {
      return Math.abs(a) <= Math.abs(b) ? idx : idx + 1;
    }
    return null;
  };

  for (let d = 0; d <= limit; d += 1) {
    const right = checkEdge(center + d);
    if (right !== null) return right;
    if (d > 0) {
      const left = checkEdge(center - d);
      if (left !== null) return left;
    }
  }
  return center;
}

/** Parse uncompressed PCM16 / PCM24 / IEEE Float32 RIFF WAV bytes cleanly. */
export function decodeWavArrayBuffer(arrayBuffer) {
  const bytes = new Uint8Array(arrayBuffer);
  if (bytes.length < 44) {
    throw new Error('File too short to be a valid RIFF WAV');
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (offset) => String.fromCharCode(bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]);
  if (tag(0) !== 'RIFF' || tag(8) !== 'WAVE') {
    throw new Error('Unsupported file container: expected RIFF/WAVE header');
  }
  let audioFormat = 0;
  let channels = 0;
  let sampleRate = 0;
  let bitsPerSample = 0;
  let dataOffset = -1;
  let dataSize = 0;
  let offset = 12;
  while (offset + 8 <= bytes.length) {
    const id = tag(offset);
    const size = view.getUint32(offset + 4, true);
    const body = offset + 8;
    if (body + size > bytes.length) break;
    if (id === 'fmt ' && size >= 16) {
      audioFormat = view.getUint16(body, true);
      channels = view.getUint16(body + 2, true);
      sampleRate = view.getUint32(body + 4, true);
      bitsPerSample = view.getUint16(body + 14, true);
    } else if (id === 'data') {
      dataOffset = body;
      dataSize = size;
      break;
    }
    offset = body + size + (size % 2);
  }
  if (dataOffset < 0 || channels < 1 || sampleRate < 1) {
    throw new Error('WAV missing valid fmt or data chunks');
  }
  if (!((audioFormat === 1 && (bitsPerSample === 16 || bitsPerSample === 24)) || (audioFormat === 3 && bitsPerSample === 32))) {
    throw new Error(`Unsupported WAV encoding format=${audioFormat} bits=${bitsPerSample}`);
  }
  const bytesPerSample = bitsPerSample / 8;
  const frameCount = Math.floor(dataSize / (bytesPerSample * channels));
  const samples = new Float32Array(frameCount);
  for (let frame = 0; frame < frameCount; frame += 1) {
    const pos = dataOffset + frame * channels * bytesPerSample;
    if (audioFormat === 3) {
      samples[frame] = clamp(view.getFloat32(pos, true), -1, 1);
    } else if (bitsPerSample === 16) {
      samples[frame] = view.getInt16(pos, true) / 32768;
    } else {
      const b0 = bytes[pos];
      const b1 = bytes[pos + 1];
      const b2 = bytes[pos + 2];
      let int24 = b0 | (b1 << 8) | (b2 << 16);
      if (int24 & 0x800000) int24 |= ~0xffffff;
      samples[frame] = int24 / 8388608;
    }
  }
  return { sampleRateHz: sampleRate, channelCount: channels, samples };
}

function createSyntheticSample() {
  const sampleRateHz = 48_000;
  const frames = 24_000;
  const samples = new Float32Array(frames);
  for (let i = 0; i < frames; i += 1) {
    const t = i / sampleRateHz;
    const env = Math.exp(-t * 7.5);
    samples[i] = Math.sin(2 * Math.PI * (110 + 180 * Math.exp(-t * 35)) * t) * env * 0.85;
  }
  return { id: 'default_sample', name: 'Test Kick.wav', sampleRateHz, channelCount: 1, samples };
}

function reduceBuckets(samples, bucketsCount = 512) {
  const count = Math.min(bucketsCount, samples.length);
  const buckets = [];
  for (let i = 0; i < count; i += 1) {
    const start = Math.floor((i * samples.length) / count);
    const end = Math.max(start + 1, Math.floor(((i + 1) * samples.length) / count));
    let min = 1;
    let max = -1;
    for (let j = start; j < end; j += 1) {
      if (samples[j] < min) min = samples[j];
      if (samples[j] > max) max = samples[j];
    }
    buckets.push({ startFrame: String(start), endFrame: String(end), min, max });
  }
  return buckets;
}

/** Browser-preview sampler engine supporting real WAV decode, undo/redo, metering, and latency preview. */
export class PreviewClient {
  constructor() {
    this.sample = createSyntheticSample();
    this.generation = 1;
    this.revision = 1;
    this.gestureActive = false;
    this.preGestureState = null;
    this.peakLinear = [0, 0];
    this.latencySimulated = false;
    this.state = {
      paramValues: Object.fromEntries(PARAMETER_SPECS.map((p) => [p.id, physicalToNormalized(p, p.physicalDefault)])),
      latencySimulated: false,
      sample: this.sample,
    };
    this.undoStack = [];
    this.redoStack = [];
    this.audioCtx = null;
    this.activeVoices = new Map();
  }

  snapshotState() {
    return {
      paramValues: { ...this.state.paramValues },
      latencySimulated: this.state.latencySimulated,
      sample: this.state.sample,
    };
  }

  snapFrame(targetFrame, minFrame = 0, maxFrame = this.state.sample.samples.length) {
    const clamped = clamp(Math.round(targetFrame), minFrame, maxFrame);
    if ((this.state.paramValues['sampler.snap_zero_crossing'] ?? 0) >= 0.5) {
      return findNearestZeroCrossing(this.state.sample.samples, clamped, minFrame, maxFrame);
    }
    return clamped;
  }

  derivedBounds() {
    const pv = this.state.paramValues;
    const samples = this.state.sample.samples;
    const total = samples.length;
    const snap = (pv['sampler.snap_zero_crossing'] ?? 0) >= 0.5;
    let startFrame = clamp(Math.round((pv['sampler.start_offset'] ?? 0) * total), 0, Math.max(0, total - 2));
    let endFrame = clamp(Math.round((pv['sampler.end_offset'] ?? 1) * total), startFrame + 1, total);
    if (snap) {
      startFrame = findNearestZeroCrossing(samples, startFrame, 0, Math.max(0, endFrame - 1));
      endFrame = findNearestZeroCrossing(samples, endFrame, startFrame + 1, total);
    }
    const span = Math.max(1, endFrame - startFrame);
    const rawLoopEnd = Math.round(startFrame + (pv['sampler.loop_end'] ?? 1) * span);
    let loopEndFrame = clamp(rawLoopEnd, startFrame + 1, endFrame);
    const rawLoopStart = Math.round(startFrame + (pv['sampler.loop_start'] ?? 0) * span);
    let loopStartFrame = clamp(rawLoopStart, startFrame, loopEndFrame - 1);
    if (snap) {
      loopEndFrame = findNearestZeroCrossing(samples, loopEndFrame, startFrame + 1, endFrame);
      loopStartFrame = findNearestZeroCrossing(samples, loopStartFrame, startFrame, Math.max(startFrame, loopEndFrame - 1));
    }
    const modeIdx = Math.round(clamp(pv['sampler.loop_mode'] ?? 0, 0, 1) * 2);
    const loopMode = LOOP_MODE_KEYS[modeIdx] ?? 'off';
    const loopFade = clamp(pv['sampler.loop_fade'] ?? 0, 0, 1);
    const fadeInMs = normalizedToPhysical(this.specById('sampler.fade_in_ms'), pv['sampler.fade_in_ms'] ?? 0);
    const fadeOutMs = normalizedToPhysical(this.specById('sampler.fade_out_ms'), pv['sampler.fade_out_ms'] ?? 0);
    return {
      total,
      startFrame,
      endFrame,
      loopMode,
      loopStartFrame,
      loopEndFrame,
      loopFade,
      snapZeroCrossing: snap,
      fadeInMs,
      fadeOutMs,
    };
  }

  pushHistory(prev = this.snapshotState()) {
    this.undoStack.push(prev);
    this.redoStack = [];
    this.revision += 1;
    this.generation += 1;
  }

  latencyReport() {
    if (!this.state.latencySimulated) {
      return { totalSamples: 0, sampleRateHz: this.state.sample.sampleRateHz, totalMs: 0, contributors: [], compensations: [] };
    }
    const samples = 512;
    const ms = Number(((samples * 1000) / this.state.sample.sampleRateHz).toFixed(2));
    return {
      totalSamples: samples,
      sampleRateHz: this.state.sample.sampleRateHz,
      totalMs: ms,
      contributors: [{ nodeId: 'conv_ir', definition: 'convolution', ownSamples: samples, accumulatedSamples: samples, samples, ms, criticalPath: true }],
      compensations: [{ fromNode: 'player.audio', toNode: 'mixer.inputs', delaySamples: samples, ms }],
    };
  }

  async getSession() {
    const sample = this.state.sample;
    const bounds = this.derivedBounds();
    const parameters = PARAMETER_SPECS.map((spec) => ({
      ...spec,
      normalisedValue: this.state.paramValues[spec.id],
      normalisedDefaultValue: physicalToNormalized(spec, spec.physicalDefault),
      scope: 'instrument',
      eligibility: 'eligible',
    }));
    const region = {
      id: 'main',
      startFrame: String(bounds.startFrame),
      endFrame: String(bounds.endFrame),
      fadeInMs: bounds.fadeInMs,
      fadeOutMs: bounds.fadeOutMs,
      loop: {
        mode: bounds.loopMode,
        startFrame: String(bounds.loopStartFrame),
        endFrame: String(bounds.loopEndFrame),
        crossfadeMs: Number(((bounds.loopFade * (bounds.loopEndFrame - bounds.loopStartFrame) * 500) / sample.sampleRateHz).toFixed(1)),
      },
    };
    return {
      mode: 'preview',
      yaml: `metadata:\n  name: Simple Sampler\nsample:\n  name: ${sample.name}\n  start_frame: ${bounds.startFrame}\n  end_frame: ${bounds.endFrame}\n`,
      document: {
        generation: this.generation,
        instrumentId: 'dandrum.simple-sampler',
        moduleType: 'simple_sampler',
        parameters,
        sources: [{ id: sample.id, name: sample.name, sampleRateHz: sample.sampleRateHz, channelCount: sample.channelCount, frameCount: String(sample.samples.length), regions: [region] }],
        maps: [{ id: 'main_map', zones: [{ id: 'main_zone', sourceIndex: 0, regionIndex: 0, startFrame: region.startFrame, endFrame: region.endFrame, keyLow: 0, keyHigh: 127 }] }],
        latency: this.latencyReport(),
      },
      connection: {
        revision: String(this.revision),
        history: { undoCount: this.undoStack.length, redoCount: this.redoStack.length },
      },
    };
  }

  async getWaveform(sourceIndex = 0, buckets = 512) {
    const samples = sourceIndex === 0 ? this.state.sample.samples : new Float32Array(0);
    return {
      sourceIndex,
      channel: 0,
      sampleRateHz: this.state.sample.sampleRateHz,
      channelCount: this.state.sample.channelCount,
      frameCount: String(samples.length),
      startFrame: '0',
      endFrame: String(samples.length),
      buckets: reduceBuckets(samples, buckets),
    };
  }

  async getTelemetry() {
    const peaks = [0, 1].map((i) => {
      const p = this.peakLinear[i];
      this.peakLinear[i] *= 0.6;
      return p <= 1e-4 ? -90 : clamp(20 * Math.log10(p), -90, 6);
    });
    return { outputPeaksDb: [peaks[0], peaks[1]], latency: this.latencyReport(), generation: this.generation, revision: String(this.revision), jobActive: false };
  }

  async beginGesture() {
    if (!this.gestureActive) {
      this.gestureActive = true;
      this.preGestureState = this.snapshotState();
    }
  }

  async setParameter(parameterId, normalizedValue) {
    const next = clamp(normalizedValue, 0, 1);
    if (!this.gestureActive) {
      const prev = this.snapshotState();
      if (prev.paramValues[parameterId] !== next) {
        this.state.paramValues[parameterId] = next;
        this.pushHistory(prev);
      }
      return;
    }
    this.state.paramValues[parameterId] = next;
  }

  async endGesture(parameterId) {
    if (!this.gestureActive) return;
    this.gestureActive = false;
    if (this.preGestureState && this.preGestureState.paramValues[parameterId] !== this.state.paramValues[parameterId]) {
      this.pushHistory(this.preGestureState);
    }
    this.preGestureState = null;
  }

  specById(id) {
    return PARAMETER_SPECS.find((p) => p.id === id);
  }

  async noteOn(note, velocity = 0.85) {
    const gainDb = normalizedToPhysical(this.specById('sampler.level'), this.state.paramValues['sampler.level']);
    const pan = normalizedToPhysical(this.specById('sampler.pan'), this.state.paramValues['sampler.pan']) / 100;
    const pitch = normalizedToPhysical(this.specById('sampler.pitch_semitones'), this.state.paramValues['sampler.pitch_semitones']);
    const linearGain = Math.pow(10, gainDb / 20) * clamp(velocity, 0.05, 1);
    this.peakLinear = [clamp(linearGain * (1 - Math.max(0, pan) * 0.5), 0, 1.5), clamp(linearGain * (1 - Math.max(0, -pan) * 0.5), 0, 1.5)];
    await this.playWebAudio(note, linearGain, pan, pitch);
  }

  async playWebAudio(note, gain, pan, pitchSemis) {
    const AudioCtx = typeof globalThis !== 'undefined' ? globalThis.AudioContext || globalThis.webkitAudioContext : null;
    if (!AudioCtx) return;
    let ctx;
    let resumePromise = null;
    try {
      this.audioCtx = this.audioCtx ?? new AudioCtx();
      ctx = this.audioCtx;
      if (ctx.state === 'suspended') {
        resumePromise = ctx.resume();
      }
    } catch (err) {
      throw new TriggerFaultError({
        code: 'audioPlaybackError',
        message: err?.message || 'Unable to initialize browser AudioContext',
        revision: String(this.revision),
        generation: this.generation,
      });
    }
    try {
      if (resumePromise) {
        await resumePromise;
      }
      const srcData = this.state.sample.samples;
      const sampleRate = this.state.sample.sampleRateHz;
      const { startFrame, endFrame, loopMode, loopStartFrame, loopEndFrame, loopFade, fadeInMs, fadeOutMs } =
        this.derivedBounds();
      const looping = loopMode !== 'off';
      const loopSpan = Math.max(1, loopEndFrame - loopStartFrame);

      let playData = srcData;
      let effectiveLoopEnd = loopEndFrame;
      if (loopMode === 'ping_pong') {
        playData = new Float32Array(loopEndFrame + loopSpan);
        playData.set(srcData.subarray(0, loopEndFrame), 0);
        for (let i = 0; i < loopSpan; i += 1) {
          playData[loopEndFrame + i] = srcData[loopEndFrame - 1 - i];
        }
        effectiveLoopEnd = loopEndFrame + loopSpan;
      } else if (looping) {
        playData = new Float32Array(srcData);
      }

      if (looping && loopFade > 0.005) {
        const xfadeFrames = Math.max(1, Math.min(Math.floor(loopSpan * 0.45), Math.round(loopSpan * loopFade * 0.5)));
        for (let i = 0; i < xfadeFrames; i += 1) {
          const w = (i + 0.5) / xfadeFrames;
          const tailIdx = effectiveLoopEnd - xfadeFrames + i;
          const headIdx = loopStartFrame + i;
          const headSample = playData[headIdx] ?? 0;
          const tailSample = playData[tailIdx] ?? 0;
          playData[tailIdx] = tailSample * (1 - w) + headSample * w;
        }
      }

      const buffer = ctx.createBuffer(1, playData.length, sampleRate);
      buffer.copyToChannel(playData, 0);
      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.loop = looping;
      if (looping) {
        source.loopStart = loopStartFrame / sampleRate;
        source.loopEnd = Math.max((loopStartFrame + 1) / sampleRate, effectiveLoopEnd / sampleRate);
      }
      const semitones = note - 60 + pitchSemis;
      const rate = Math.pow(2, semitones / 12);
      source.playbackRate.value = rate;
      const amp = ctx.createGain();
      const targetGain = clamp(gain, 0, 1.5);
      const now = ctx.currentTime ?? 0;
      const playDurationSec = Math.max(1, endFrame - startFrame) / (sampleRate * rate);
      const fadeInSec = Math.min(playDurationSec * 0.5, fadeInMs / 1000);
      const fadeOutSec = Math.min(playDurationSec * 0.5, fadeOutMs / 1000);

      if (fadeInSec > 0.0005 && amp.gain.setValueAtTime && amp.gain.linearRampToValueAtTime) {
        amp.gain.setValueAtTime(0, now);
        amp.gain.linearRampToValueAtTime(targetGain, now + fadeInSec);
      } else {
        amp.gain.value = targetGain;
        amp.gain.setValueAtTime?.(targetGain, now);
      }
      if (!looping && fadeOutSec > 0.0005 && amp.gain.setValueAtTime && amp.gain.linearRampToValueAtTime) {
        const rampStart = Math.max(now + fadeInSec, now + playDurationSec - fadeOutSec);
        amp.gain.setValueAtTime(targetGain, rampStart);
        amp.gain.linearRampToValueAtTime(0, now + playDurationSec);
      }

      const panner = ctx.createStereoPanner ? ctx.createStereoPanner() : null;
      if (panner) {
        panner.pan.value = clamp(pan, -1, 1);
        source.connect(amp).connect(panner).connect(ctx.destination);
      } else {
        source.connect(amp).connect(ctx.destination);
      }
      const entry = { source, amp, ctx, looped: looping, fadeOutSec: Math.max(0.015, fadeOutMs / 1000) };
      const voices = this.activeVoices.get(note) ?? new Set();
      voices.add(entry);
      this.activeVoices.set(note, voices);
      source.onended = () => {
        voices.delete(entry);
        if (voices.size === 0) this.activeVoices.delete(note);
      };
      const offsetSec = startFrame / sampleRate;
      if (looping) {
        source.start(0, offsetSec);
      } else {
        source.start(0, offsetSec, Math.max(1, endFrame - startFrame) / sampleRate);
      }
    } catch (err) {
      throw new TriggerFaultError({
        code: 'audioPlaybackError',
        message: err?.message || 'Browser AudioContext blocked or failed playback',
        revision: String(this.revision),
        generation: this.generation,
      });
    }
  }

  async noteOff(note) {
    const voices = this.activeVoices.get(note);
    if (!voices || voices.size === 0) return;
    const { loopMode } = this.derivedBounds();
    for (const entry of voices) {
      if (!entry.looped && loopMode === 'off') continue;
      try {
        const now = entry.ctx.currentTime ?? 0;
        const releaseSec = entry.fadeOutSec ?? 0.015;
        entry.amp.gain.setValueAtTime?.(entry.amp.gain.value, now);
        entry.amp.gain.linearRampToValueAtTime?.(0, now + releaseSec);
        entry.source.stop(now + releaseSec + 0.005);
      } catch {
        // Ignore already-stopped AudioBufferSourceNodes cleanly.
      }
      voices.delete(entry);
    }
    if (voices.size === 0) this.activeVoices.delete(note);
  }
  async noteHeartbeat() {}

  async updateRegion({ startFrame, endFrame, loopEnabled, loopMode, loopStartFrame, loopEndFrame }) {
    const prev = this.snapshotState();
    const bounds = this.derivedBounds();
    const total = bounds.total || 1;
    let nextStart = bounds.startFrame;
    let nextEnd = bounds.endFrame;
    if (startFrame !== undefined && Number.isFinite(startFrame)) {
      nextStart = clamp(Math.round(startFrame), 0, Math.max(0, nextEnd - 1));
      this.state.paramValues['sampler.start_offset'] = nextStart / total;
    }
    if (endFrame !== undefined && Number.isFinite(endFrame)) {
      nextEnd = clamp(Math.round(endFrame), nextStart + 1, total);
      this.state.paramValues['sampler.end_offset'] = nextEnd / total;
    }
    const span = Math.max(1, nextEnd - nextStart);
    if (loopMode !== undefined) {
      const idx = Math.max(0, LOOP_MODE_KEYS.indexOf(loopMode));
      this.state.paramValues['sampler.loop_mode'] = idx / 2;
    } else if (loopEnabled !== undefined) {
      this.state.paramValues['sampler.loop_mode'] = loopEnabled ? 0.5 : 0;
    }
    if (loopStartFrame !== undefined && Number.isFinite(loopStartFrame)) {
      const clampedStart = clamp(Math.round(loopStartFrame), nextStart, nextEnd - 1);
      this.state.paramValues['sampler.loop_start'] = (clampedStart - nextStart) / span;
    }
    if (loopEndFrame !== undefined && Number.isFinite(loopEndFrame)) {
      const clampedEnd = clamp(Math.round(loopEndFrame), nextStart + 1, nextEnd);
      this.state.paramValues['sampler.loop_end'] = (clampedEnd - nextStart) / span;
    }
    this.pushHistory(prev);
    return this.getSession();
  }

  async toggleLatencySimulation(enabled) {
    const prev = this.snapshotState();
    this.state.latencySimulated = Boolean(enabled);
    this.pushHistory(prev);
    return this.getSession();
  }

  async loadSampleFile(file) {
    try {
      const buffer = await file.arrayBuffer();
      const decoded = decodeWavArrayBuffer(buffer);
      const prev = this.snapshotState();
      this.state.sample = { id: 'user_sample', name: file.name || 'Loaded.wav', ...decoded };
      this.state.paramValues['sampler.start_offset'] = 0;
      this.state.paramValues['sampler.end_offset'] = 1;
      this.state.paramValues['sampler.loop_start'] = 0;
      this.state.paramValues['sampler.loop_end'] = 1;
      this.pushHistory(prev);
      return this.getSession();
    } catch (err) {
      throw new TriggerFaultError({
        code: 'unsupportedAudioFile',
        message: err?.message || `Unsupported file: ${file?.name ?? 'unknown'}`,
        details: { fileName: file?.name, fileType: file?.type },
        revision: String(this.revision),
        generation: this.generation,
      });
    }
  }

  async undo() {
    if (this.undoStack.length === 0) return this.getSession();
    this.redoStack.push(this.snapshotState());
    this.state = this.undoStack.pop();
    this.revision += 1;
    this.generation += 1;
    return this.getSession();
  }

  async redo() {
    if (this.redoStack.length === 0) return this.getSession();
    this.undoStack.push(this.snapshotState());
    this.state = this.redoStack.pop();
    this.revision += 1;
    this.generation += 1;
    return this.getSession();
  }
}
