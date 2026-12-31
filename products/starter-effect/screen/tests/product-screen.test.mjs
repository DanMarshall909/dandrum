// What the page does that is not drawing: finding the product, holding a note, and reading the product's
// state and controls. The product here is the generated silent stand-in or a host that records its calls.
import assert from 'node:assert/strict';
import test from 'node:test';

import {
  HEARTBEAT_MILLISECONDS, NOTE, PRODUCT_GLOBAL, SILENT_CONTROL_PLACE, UNKNOWN_PRODUCT, VELOCITY,
  connect, connection, createNoteKey, moveControl, playsNotes, productDetails, readConnection, readControl,
} from '../src/product-screen.mjs';

const details = { name: 'bright-keys', title: 'Bright Keys', kind: 'instrument', controls: ['level'] };

/** A host as a JUCE browser gives it to the page, answering from `answers` and recording each call. */
function hostScope(answers = {}) {
  const calls = [];
  const backend = {
    getNativeFunction: name => async (...args) => {
      calls.push([name, ...args]);
      const answer = answers[name];
      return typeof answer === 'function' ? answer(...args) : { ok: true, result: answer ?? {} };
    },
    addEventListener: () => 1,
    removeEventListener: () => {},
  };
  return { scope: { __JUCE__: { backend } }, calls };
}

/** Timers the test fires by hand. */
function manualTimers() {
  const running = new Map();
  let next = 1;
  return {
    setInterval: (callback, milliseconds) => { running.set(next, { callback, milliseconds }); return next++; },
    clearInterval: token => { running.delete(token); },
    running,
    fire: () => { for (const { callback } of [...running.values()]) callback(); },
  };
}

const settled = () => new Promise(resolve => setImmediate(resolve));

test('the product\'s details come from the generated file, and a page without them still has a title', () => {
  assert.deepEqual(productDetails({ [PRODUCT_GLOBAL]: details }), details);
  assert.deepEqual(productDetails({}), { ...UNKNOWN_PRODUCT, controls: [] });
  assert.deepEqual(productDetails(undefined).title, UNKNOWN_PRODUCT.title);
  assert.deepEqual(productDetails({ [PRODUCT_GLOBAL]: { title: 'Odd', controls: 'level' } }).controls, [], 'controls that are not a list are none');
});

test('a page in a browser by itself is a silent preview whose calls do not fail', async () => {
  const { silent, bindings } = connect({}, details);
  assert.equal(silent, true);
  assert.deepEqual(await readConnection(bindings, details, silent), { status: connection.silent, title: 'Bright Keys', detail: '' });
  assert.deepEqual(await bindings.noteOn({ note: NOTE, velocity: VELOCITY }), {});
  assert.deepEqual(await bindings.noteHeartbeat(), {});
  assert.deepEqual(await bindings.noteOff({ note: NOTE }), {});
  assert.deepEqual(await readControl(bindings, 'level'),
    { name: 'level', normalised: SILENT_CONTROL_PLACE, value: SILENT_CONTROL_PLACE, text: '50%', problem: '' });
  assert.deepEqual(await moveControl(bindings, 'level', 0.25), { name: 'level', normalised: 0.25, value: 0.25, text: '25%', problem: '' });
  assert.deepEqual(await readControl(bindings, 'level'), { name: 'level', normalised: 0.25, value: 0.25, text: '25%', problem: '' },
    'the preview remembers where a control was put');
});

test('a page shown by a product talks to that product', async () => {
  const { scope, calls } = hostScope({ getState: { title: 'Bright Keys Mk II', kind: 'instrument', ready: true, error: '' } });
  const { silent, bindings } = connect(scope, details);
  assert.equal(silent, false);
  assert.deepEqual(await readConnection(bindings, details, silent), { status: connection.connected, title: 'Bright Keys Mk II', detail: '' });
  assert.deepEqual(calls, [['getState', {}]]);
});

test('a product that is not ready, or does not answer as declared, is shown as not connected with the reason', async () => {
  const unready = hostScope({ getState: { title: 'Bright Keys', kind: 'instrument', ready: false, error: 'patch.yaml: no output' } });
  assert.deepEqual(await readConnection(connect(unready.scope, details).bindings, details, false),
    { status: connection.failed, title: 'Bright Keys', detail: 'patch.yaml: no output' });
  const refusing = hostScope({ getState: () => ({ ok: false, error: { code: 'unknown_call', message: "'getState' is not a declared call" } }) });
  assert.deepEqual(await readConnection(connect(refusing.scope, details).bindings, details, false),
    { status: connection.failed, title: 'Bright Keys', detail: "'getState' is not a declared call" });
});

test('holding the key starts the note once, says each second that the page is there, and ends the note on release', async () => {
  const { scope, calls } = hostScope();
  const timers = manualTimers();
  const key = createNoteKey(connect(scope, details).bindings, { timers });
  assert.equal(key.held, false);
  key.press();
  key.press(); // a key that repeats, or a second pointer
  assert.equal(key.held, true);
  assert.deepEqual([...timers.running.values()].map(timer => timer.milliseconds), [HEARTBEAT_MILLISECONDS]);
  timers.fire();
  timers.fire();
  key.release();
  key.release();
  assert.equal(key.held, false);
  assert.equal(timers.running.size, 0, 'a released key stops saying the page is there');
  await settled();
  assert.deepEqual(calls, [
    ['noteOn', { note: NOTE, velocity: VELOCITY }], ['noteHeartbeat', {}], ['noteHeartbeat', {}], ['noteOff', { note: NOTE }]]);
});

test('a refused note is reported and does not break the key', async () => {
  const { scope } = hostScope({ noteOn: () => ({ ok: false, error: { code: 'refused', message: 'no' } }) });
  const errors = [];
  const key = createNoteKey(connect(scope, details).bindings, { timers: manualTimers(), onError: error => errors.push(error.code) });
  key.press();
  await settled();
  key.release();
  await settled();
  assert.deepEqual(errors, ['refused']);
  assert.equal(key.held, false);
});

test('a control is read and moved through the product, and one the product does not have says so', async () => {
  const level = { normalised: 0.5, value: -6, text: '-6.0 dB' };
  const { scope, calls } = hostScope({
    getControl: ({ name }) => (name === 'level' ? { ok: true, result: level }
      : { ok: false, error: { code: 'refused', message: `getControl: '${name}' is not a control of this product` } }),
    setControl: ({ normalised }) => ({ ok: true, result: { normalised, value: 0, text: '0.0 dB' } }),
  });
  const { bindings } = connect(scope, details);
  assert.deepEqual(await readControl(bindings, 'level'), { name: 'level', ...level, problem: '' });
  assert.deepEqual(await moveControl(bindings, 'level', 1), { name: 'level', normalised: 1, value: 0, text: '0.0 dB', problem: '' });
  assert.deepEqual(await readControl(bindings, 'cutoff'),
    { name: 'cutoff', normalised: 0, value: 0, text: '', problem: "getControl: 'cutoff' is not a control of this product" });
  assert.equal((await moveControl(bindings, 'level', 2)).problem, "setControl: 'normalised' must be from 0 to 1", 'a place off the control is refused');
  assert.deepEqual(calls.map(call => call[0]), ['getControl', 'setControl', 'getControl']);
});

test('an effect has no notes to play', () => {
  assert.equal(playsNotes({ ...details, kind: 'effect' }), false);
  assert.equal(playsNotes(details), true);
  assert.equal(playsNotes({ ...details, kind: 'app' }), true);
});
