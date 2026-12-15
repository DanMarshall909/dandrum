import assert from 'node:assert/strict';
import test from 'node:test';
import { createTriggerActions } from '../../src/state/trigger-actions.mjs';

test('createTriggerActions catches host rejections across all mutating actions and records faults', async () => {
  const faults = [];
  const makeErr = (op) => Object.assign(new Error(`${op} failed`), { code: 'commandRejected' });
  const failingClient = {
    beginGesture: async () => { throw makeErr('beginGesture'); },
    setParameter: async () => { throw makeErr('setParameter'); },
    endGesture: async () => { throw makeErr('endGesture'); },
    undo: async () => { throw makeErr('undo'); },
    redo: async () => { throw makeErr('redo'); },
    noteOn: async () => { throw makeErr('noteOn'); },
    noteOff: async () => { throw makeErr('noteOff'); },
    loadSampleFile: async () => { throw makeErr('loadSampleFile'); },
    updateRegion: async () => { throw makeErr('updateRegion'); },
    toggleLatencySimulation: async () => { throw makeErr('toggleLatencySimulation'); },
    getSession: async () => ({}),
    getTelemetry: async () => ({ outputPeaksDb: [-90, -90] }),
  };

  let paramValues = { 'drums.level': 0.5 };
  const actions = createTriggerActions({
    client: failingClient,
    generation: 3,
    paramValues,
    setParamValues: (updater) => {
      paramValues = typeof updater === 'function' ? updater(paramValues) : updater;
    },
    applySessionSnapshot: async () => {},
    setSelectedNote: () => {},
    setActiveNotes: () => {},
    setTelemetry: () => {},
    setQwertyEnabled: () => {},
    setFaultDrawerOpen: () => {},
    setFaultLog: () => {},
    recordFault: (err) => faults.push(err.message),
  });

  const meta = { id: 'drums.level', type: 'float', minValue: 0, maxValue: 1, normalisedDefaultValue: 0.25 };

  await actions.beginGesture('drums.level');
  await actions.setParameter('drums.level', 0.8);
  await actions.endGesture('drums.level');
  await actions.stepParameter(meta, 1);
  await actions.resetParameter(meta);
  await actions.undo();
  await actions.redo();
  await actions.noteOn(60, 0.85);
  await actions.noteOff(60);
  await actions.loadSampleFile({ name: 'bad.wav' });
  await actions.updateRegion({ startFrame: 10 });
  await actions.toggleLatencySimulation(true);
  const committed = await actions.commitParameterText(meta, '0.4');
  assert.equal(committed, false);

  assert.deepEqual(faults, [
    'beginGesture failed',
    'setParameter failed',
    'endGesture failed',
    'setParameter failed',
    'setParameter failed',
    'undo failed',
    'redo failed',
    'noteOn failed',
    'noteOff failed',
    'loadSampleFile failed',
    'updateRegion failed',
    'toggleLatencySimulation failed',
    'setParameter failed',
  ]);
});
