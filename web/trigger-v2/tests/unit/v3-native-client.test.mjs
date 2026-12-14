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
