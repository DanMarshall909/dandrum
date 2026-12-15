import assert from 'node:assert/strict';
import test from 'node:test';
import {
  PreviewClient,
  decodeWavArrayBuffer,
  findNearestZeroCrossing,
} from '../../src/engine/preview-client.mjs';

function makePcm16Wav(frames = 256, sampleRate = 48_000) {
  const bytes = new ArrayBuffer(44 + frames * 2);
  const view = new DataView(bytes);
  const writeStr = (off, s) => [...s].forEach((ch, i) => view.setUint8(off + i, ch.charCodeAt(0)));
  writeStr(0, 'RIFF');
  view.setUint32(4, 36 + frames * 2, true);
  writeStr(8, 'WAVE');
  writeStr(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  writeStr(36, 'data');
  view.setUint32(40, frames * 2, true);
  for (let i = 0; i < frames; i += 1) {
    view.setInt16(44 + i * 2, i % 2 === 0 ? 16000 : -16000, true);
  }
  return bytes;
}

test('PreviewClient edits parameters, undoes/redoes, decodes WAVs, simulates latency, and emits structured faults', async () => {
  const client = new PreviewClient();
  const initial = await client.getSession();
  assert.equal(initial.document.parameters.length, 12);
  const byId = (snap, id) => snap.document.parameters.find((p) => p.id === id);
  const gainBefore = byId(initial, 'sampler.level').normalisedValue;

  await client.setParameter('sampler.level', 0.25);
  let snap = await client.getSession();
  assert.equal(byId(snap, 'sampler.level').normalisedValue, 0.25);
  assert.equal(snap.connection.history.undoCount, 1);

  snap = await client.undo();
  assert.equal(byId(snap, 'sampler.level').normalisedValue, gainBefore);
  snap = await client.redo();
  assert.equal(byId(snap, 'sampler.level').normalisedValue, 0.25);

  await client.noteOn(60, 0.9);
  const tel = await client.getTelemetry();
  assert(tel.outputPeaksDb[0] > -90);

  snap = await client.toggleLatencySimulation(true);
  assert.equal(snap.document.latency.totalSamples, 512);
  assert.equal(snap.document.latency.contributors[0].criticalPath, true);

  const wavBytes = makePcm16Wav(512, 44_100);
  const decoded = decodeWavArrayBuffer(wavBytes);
  assert.equal(decoded.sampleRateHz, 44_100);
  assert.equal(decoded.samples.length, 512);

  snap = await client.loadSampleFile({ name: 'snare.wav', arrayBuffer: async () => wavBytes });
  assert.equal(snap.document.sources[0].name, 'snare.wav');

  await assert.rejects(
    () => client.loadSampleFile({ name: 'notes.txt', arrayBuffer: async () => new TextEncoder().encode('not audio').buffer }),
    (err) => err.code === 'unsupportedAudioFile' && err.revision !== undefined,
  );
  // Active sample preserved after fault
  const afterFault = await client.getSession();
  assert.equal(afterFault.document.sources[0].name, 'snare.wav');
});

test('PreviewClient awaits suspended AudioContext.resume before starting and stops looped voices on noteOff', async () => {
  const events = [];
  const originalAudioContext = globalThis.AudioContext;
  class MockAudioContext {
    constructor() {
      this.state = 'suspended';
      this.currentTime = 1.5;
      this.destination = {};
    }
    async resume() {
      await new Promise((r) => setTimeout(r, 10));
      this.state = 'running';
      events.push('resume');
    }
    createBuffer(channels, length, sampleRate) {
      return { channels, length, sampleRate, copyToChannel() {} };
    }
    createBufferSource() {
      const node = {
        buffer: null,
        loop: false,
        loopStart: 0,
        loopEnd: 0,
        playbackRate: { value: 1 },
        onended: null,
        connect(dest) { return dest; },
        start() {
          events.push({ type: 'start', state: mockCtx.state, loopStart: node.loopStart, loopEnd: node.loopEnd });
          if (mockCtx.state !== 'running') {
            throw new Error('started before AudioContext resumed');
          }
        },
        stop(when) {
          events.push(`stop:${when}`);
          node.onended?.();
        },
      };
      return node;
    }
    createGain() {
      return {
        gain: {
          value: 1,
          setValueAtTime(v) { this.value = v; },
          linearRampToValueAtTime() {},
        },
        connect(dest) { return dest; },
      };
    }
    createStereoPanner() {
      return { pan: { value: 0 }, connect(dest) { return dest; } };
    }
  }
  let mockCtx;
  globalThis.AudioContext = function () {
    mockCtx = new MockAudioContext();
    return mockCtx;
  };
  try {
    const client = new PreviewClient();
    const updated = await client.updateRegion({ loopEnabled: true, loopStartFrame: 4800, loopEndFrame: 12000 });
    assert.deepEqual(updated.document.sources[0].regions[0].loop, {
      mode: 'forward',
      startFrame: '4800',
      endFrame: '12000',
      crossfadeMs: 0,
    });
    await client.noteOn(60, 0.8);
    assert.equal(events[0], 'resume');
    assert.equal(events[1].type, 'start');
    assert.equal(events[1].loopStart, 0.1);
    assert.equal(events[1].loopEnd, 0.25);
    await client.noteOff(60);
    assert.equal(events.some((e) => typeof e === 'string' && e.startsWith('stop:')), true);

    await client.updateRegion({ loopMode: 'ping_pong' });
    await client.noteOn(60, 0.8);
    assert.equal(events[3].type, 'start');
    assert.equal(events[3].loopStart, 0.1);
    assert.equal(events[3].loopEnd, 0.4);
    await client.noteOff(60);

    await client.undo();
    const gainRamps = [];
    const createGainOrig = mockCtx.createGain.bind(mockCtx);
    mockCtx.createGain = () => {
      const node = createGainOrig();
      const origSet = node.gain.setValueAtTime.bind(node.gain);
      const origRamp = node.gain.linearRampToValueAtTime.bind(node.gain);
      node.gain.setValueAtTime = (v, t) => {
        gainRamps.push({ op: 'set', v, t });
        return origSet(v, t);
      };
      node.gain.linearRampToValueAtTime = (v, t) => {
        gainRamps.push({ op: 'ramp', v, t });
        return origRamp(v, t);
      };
      return node;
    };

    // Zero-crossing snap finds nearest crossing on synthetic sine and updates derived region start
    const sine = new Float32Array(256);
    for (let i = 0; i < 256; i += 1) sine[i] = Math.sin((2 * Math.PI * i) / 64);
    assert.equal(findNearestZeroCrossing(sine, 29, 0, 255), 32);

    await client.setParameter('sampler.fade_in_ms', 0.2);
    await client.setParameter('sampler.fade_out_ms', 0.3);
    await client.setParameter('sampler.snap_zero_crossing', 1);
    await client.setParameter('sampler.start_offset', 0.013);
    const snappedSession = await client.getSession();
    const snappedFrame = Number(snappedSession.document.sources[0].regions[0].startFrame);
    assert(Math.abs(client.state.sample.samples[snappedFrame]) < 0.05);

    await client.noteOn(60, 0.8);
    assert.equal(gainRamps.some((r) => r.op === 'set' && r.v === 0), true);
    assert.equal(gainRamps.some((r) => r.op === 'ramp' && r.v > 0), true);

    const undone = await client.undo();
    assert.notEqual(undone.document.sources[0].regions[0].startFrame, String(snappedFrame));
  } finally {
    if (originalAudioContext === undefined) {
      delete globalThis.AudioContext;
    } else {
      globalThis.AudioContext = originalAudioContext;
    }
  }
});
