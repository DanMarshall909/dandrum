import { clamp, normalizedToPhysical, physicalToNormalized } from './metadata-format.mjs';
import { TriggerFaultError } from './v3-native-client.mjs';

const PARAMETER_SPECS = [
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
];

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
      startFrame: 0,
      endFrame: this.sample.samples.length,
      loopEnabled: false,
      loopStartFrame: 0,
      loopEndFrame: this.sample.samples.length,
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
      startFrame: this.state.startFrame,
      endFrame: this.state.endFrame,
      loopEnabled: this.state.loopEnabled,
      loopStartFrame: this.state.loopStartFrame,
      loopEndFrame: this.state.loopEndFrame,
      latencySimulated: this.state.latencySimulated,
      sample: this.state.sample,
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
    const parameters = PARAMETER_SPECS.map((spec) => ({
      ...spec,
      normalisedValue: this.state.paramValues[spec.id],
      normalisedDefaultValue: physicalToNormalized(spec, spec.physicalDefault),
      scope: 'instrument',
      eligibility: 'eligible',
    }));
    const region = {
      id: 'main',
      startFrame: String(this.state.startFrame),
      endFrame: String(this.state.endFrame),
      loop: {
        mode: this.state.loopEnabled ? 'forward' : 'off',
        startFrame: String(this.state.loopStartFrame),
        endFrame: String(this.state.loopEndFrame),
      },
    };
    return {
      mode: 'preview',
      yaml: `metadata:\n  name: Simple Sampler\nsample:\n  name: ${sample.name}\n  start_frame: ${this.state.startFrame}\n  end_frame: ${this.state.endFrame}\n`,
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

  async noteOn(note, velocity = 0.85) {
    const gainDb = normalizedToPhysical(PARAMETER_SPECS[0], this.state.paramValues['sampler.level']);
    const pan = normalizedToPhysical(PARAMETER_SPECS[1], this.state.paramValues['sampler.pan']) / 100;
    const pitch = normalizedToPhysical(PARAMETER_SPECS[2], this.state.paramValues['sampler.pitch_semitones']);
    const startPct = normalizedToPhysical(PARAMETER_SPECS[3], this.state.paramValues['sampler.start_offset']) / 100;
    const linearGain = Math.pow(10, gainDb / 20) * clamp(velocity, 0.05, 1);
    this.peakLinear = [clamp(linearGain * (1 - Math.max(0, pan) * 0.5), 0, 1.5), clamp(linearGain * (1 - Math.max(0, -pan) * 0.5), 0, 1.5)];
    await this.playWebAudio(note, linearGain, pan, pitch, startPct);
  }

  async playWebAudio(note, gain, pan, pitchSemis, startPct) {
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
      const spanFrames = Math.max(0, this.state.endFrame - this.state.startFrame);
      const offsetFrames = Math.min(
        this.state.endFrame - 1,
        Math.round(this.state.startFrame + spanFrames * startPct),
      );
      const length = Math.max(1, this.state.endFrame - offsetFrames);
      const buffer = ctx.createBuffer(1, srcData.length, sampleRate);
      buffer.copyToChannel(srcData, 0);
      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.loop = this.state.loopEnabled;
      if (source.loop) {
        source.loopStart = this.state.loopStartFrame / sampleRate;
        source.loopEnd = Math.max(
          (this.state.loopStartFrame + 1) / sampleRate,
          this.state.loopEndFrame / sampleRate,
        );
      }
      const semitones = note - 60 + pitchSemis;
      source.playbackRate.value = Math.pow(2, semitones / 12);
      const amp = ctx.createGain();
      amp.gain.value = clamp(gain, 0, 1.5);
      const panner = ctx.createStereoPanner ? ctx.createStereoPanner() : null;
      if (panner) {
        panner.pan.value = clamp(pan, -1, 1);
        source.connect(amp).connect(panner).connect(ctx.destination);
      } else {
        source.connect(amp).connect(ctx.destination);
      }
      const entry = { source, amp, ctx, looped: Boolean(source.loop) };
      const voices = this.activeVoices.get(note) ?? new Set();
      voices.add(entry);
      this.activeVoices.set(note, voices);
      source.onended = () => {
        voices.delete(entry);
        if (voices.size === 0) this.activeVoices.delete(note);
      };
      if (source.loop) {
        source.start(0, offsetFrames / sampleRate);
      } else {
        source.start(0, offsetFrames / sampleRate, length / sampleRate);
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
    for (const entry of voices) {
      if (!entry.looped && !this.state.loopEnabled) continue;
      try {
        const now = entry.ctx.currentTime ?? 0;
        entry.amp.gain.setValueAtTime?.(entry.amp.gain.value, now);
        entry.amp.gain.linearRampToValueAtTime?.(0, now + 0.015);
        entry.source.stop(now + 0.02);
      } catch {
        // Ignore already-stopped AudioBufferSourceNodes cleanly.
      }
      voices.delete(entry);
    }
    if (voices.size === 0) this.activeVoices.delete(note);
  }
  async noteHeartbeat() {}

  async updateRegion({ startFrame, endFrame, loopEnabled, loopStartFrame, loopEndFrame }) {
    const prev = this.snapshotState();
    const total = this.state.sample.samples.length;
    if (startFrame !== undefined && Number.isFinite(startFrame)) {
      this.state.startFrame = clamp(Math.round(startFrame), 0, Math.max(0, this.state.endFrame - 1));
    }
    if (endFrame !== undefined && Number.isFinite(endFrame)) {
      this.state.endFrame = clamp(Math.round(endFrame), this.state.startFrame + 1, total);
    }
    if (loopEnabled !== undefined) {
      this.state.loopEnabled = Boolean(loopEnabled);
    }
    this.state.loopEndFrame = clamp(
      Math.round(loopEndFrame !== undefined && Number.isFinite(loopEndFrame) ? loopEndFrame : this.state.loopEndFrame),
      this.state.startFrame + 1,
      this.state.endFrame,
    );
    this.state.loopStartFrame = clamp(
      Math.round(loopStartFrame !== undefined && Number.isFinite(loopStartFrame) ? loopStartFrame : this.state.loopStartFrame),
      this.state.startFrame,
      this.state.loopEndFrame - 1,
    );
    this.state.loopEndFrame = clamp(
      this.state.loopEndFrame,
      this.state.loopStartFrame + 1,
      this.state.endFrame,
    );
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
      this.state.startFrame = 0;
      this.state.endFrame = decoded.samples.length;
      this.state.loopStartFrame = 0;
      this.state.loopEndFrame = decoded.samples.length;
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
