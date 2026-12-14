import assert from 'node:assert/strict';
import test from 'node:test';
import { TriggerFaultError, V3NativeClient } from '../../src/engine/v3-native-client.mjs';

test('V3NativeClient sends version-3 named JSON envelopes and surfaces structured faults', async () => {
  const sent = [];
  let client;
  client = new V3NativeClient({
    bootstrap: { attachmentId: '7', nextRequestId: '1' },
    postMessage(wire) {
      const frame = JSON.parse(wire);
      sent.push(frame);
      queueMicrotask(() => {
        if (frame.method === 'session.get') {
          client.handleRawFrame({
            version: 3,
            instanceId: '9',
            attachmentId: '7',
            requestId: frame.requestId,
            status: 'ok',
            result: {
              yaml: 'metadata: {}',
              document: { generation: 2, instrumentId: 'dandrum.simple-sampler', parameters: [], sources: [], maps: [], latency: { totalSamples: 0, sampleRateHz: 48000, totalMs: 0, contributors: [], compensations: [] } },
              connection: { revision: '14', history: { undoCount: 1, redoCount: 0 } },
            },
          });
        } else if (frame.method === 'telemetry.get') {
          client.handleRawFrame({
            version: 3,
            instanceId: '9',
            attachmentId: '7',
            requestId: frame.requestId,
            status: 'ok',
            result: { outputPeaksDb: [-6.5, -6.5], latency: { totalSamples: 0, sampleRateHz: 48000, totalMs: 0, contributors: [], compensations: [] }, generation: 2, revision: '14', jobActive: false },
          });
        } else if (frame.method === 'session.undo') {
          client.handleRawFrame({
            version: 3,
            instanceId: '9',
            attachmentId: '7',
            requestId: frame.requestId,
            status: 'ok',
            result: { status: 'accepted', jobId: '200' },
          });
        } else if (frame.method === 'session.jobStatus') {
          client.handleRawFrame({
            version: 3,
            instanceId: '9',
            attachmentId: '7',
            requestId: frame.requestId,
            status: 'ok',
            result: { state: 'completed', revision: '15' },
          });
        } else if (frame.method === 'session.applyPatch') {
          client.handleRawFrame({
            version: 3,
            instanceId: '9',
            attachmentId: '7',
            requestId: frame.requestId,
            status: 'error',
            error: { code: 'invalidPatch', message: 'Syntax error', details: { line: 2 }, revision: '14', generation: 2 },
          });
        } else {
          client.handleRawFrame({
            version: 3,
            instanceId: '9',
            attachmentId: '7',
            requestId: frame.requestId,
            status: 'ok',
            result: { buckets: [] },
          });
        }
      });
    },
  });

  const session = await client.getSession();
  assert.equal(session.mode, 'native');
  assert.equal(session.connection.revision, '14');
  assert.equal(sent[0].version, 3);
  assert.equal(sent[0].method, 'session.get');

  const tel = await client.getTelemetry();
  assert.deepEqual(tel.outputPeaksDb, [-6.5, -6.5]);

  await client.undo();
  assert.equal(sent.some((f) => f.method === 'session.undo' && f.params.expectedRevision === '14'), true);

  await assert.rejects(() => client.applyPatch('bad: :::'), (err) => {
    assert(err instanceof TriggerFaultError);
    assert.equal(err.code, 'invalidPatch');
    assert.equal(err.generation, 2);
    return true;
  });
});

test('V3NativeClient defaults to Wry window.ipc.postMessage and webkit.messageHandlers.ipc and correlates replies via __DANDRUM__', async () => {
  const originalWindow = globalThis.window;
  try {
    for (const channelName of ['wry', 'webkitIpc']) {
      const sent = [];
      const mockWindow = {
        __DANDRUM_NATIVE__: { protocolVersion: 1, instanceId: '3', attachmentId: '11', nextRequestId: '5' },
      };
      const sendFn = (wire) => {
        const frame = JSON.parse(wire);
        sent.push(frame);
        queueMicrotask(() => {
          const payload = frame.method === 'session.get'
            ? { yaml: '', document: { generation: 1, instrumentId: 'dandrum.advanced-drum-kit', parameters: [], sources: [], maps: [], latency: { totalSamples: 0, sampleRateHz: 48000, totalMs: 0, contributors: [], compensations: [] } }, connection: { revision: '1', history: { undoCount: 0, redoCount: 0 } } }
            : frame.method === 'audio.getWaveform'
              ? { buckets: [] }
              : frame.method === 'telemetry.get'
                ? { outputPeaksDb: [-90, -90], latency: { totalSamples: 0, sampleRateHz: 48000, totalMs: 0, contributors: [], compensations: [] }, generation: 1, revision: '1', jobActive: false }
                : frame.method === 'parameter.set'
                  ? { status: 'accepted', generation: 1, sequence: 2 }
                  : { accepted: true };
          mockWindow.__DANDRUM__.receiveNativeMessage(JSON.stringify({
            version: 3,
            instanceId: '3',
            attachmentId: '11',
            requestId: frame.requestId,
            status: 'ok',
            result: payload,
          }));
        });
      };
      if (channelName === 'wry') {
        mockWindow.ipc = { postMessage: sendFn };
      } else {
        mockWindow.webkit = { messageHandlers: { ipc: { postMessage: sendFn } } };
      }
      globalThis.window = mockWindow;

      const client = new V3NativeClient();
      const session = await client.getSession();
      assert.equal(session.mode, 'native');
      await client.getWaveform(0, 128);
      await client.getTelemetry();
      await client.setParameter('drums.level', 0.5, 1);
      await client.noteOn(36, 0.9, 1);
      await client.noteOff(36, 1);

      assert.deepEqual(
        sent.map((f) => f.method),
        ['session.get', 'audio.getWaveform', 'telemetry.get', 'parameter.set', 'note.on', 'note.off'],
      );
      assert.equal(sent[0].requestId, '5');
      assert.equal(sent[1].requestId, '6');
    }
  } finally {
    if (originalWindow === undefined) {
      delete globalThis.window;
    } else {
      globalThis.window = originalWindow;
    }
  }
});
