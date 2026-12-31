import assert from 'node:assert/strict';
import test from 'node:test';
import { connect } from '../src/host.mjs';
import { NOTE_EVENT, READY_EVENT, STATE_EVENT, noteMessage } from '../src/pads.mjs';

function fakeBackend() {
  const listeners = new Map();
  const emitted = [];
  return {
    emitted,
    addEventListener: (name, listener) => listeners.set(name, listener),
    emitEvent: (name, payload) => emitted.push([name, payload]),
    deliver: (name, payload) => listeners.get(name)?.(payload),
  };
}

test('with a groovebox behind it the screen asks for the state and receives it', () => {
  const backend = fakeBackend();
  const states = [];
  const host = connect(backend, (state) => states.push(state));
  assert.equal(host.silent, false);
  assert.deepEqual(backend.emitted, [[READY_EVENT, '']], 'the screen says it is ready, so the state is sent');
  backend.deliver(STATE_EVENT, '{"groovebox":1,"track":2,"playing":true,"recording":true}');
  assert.deepEqual(states, [{ track: 2, playing: true, recording: true }]);
  backend.deliver(STATE_EVENT, 'nonsense');
  backend.deliver(STATE_EVENT, { groovebox: 1 });
  assert.equal(states.length, 1, 'a message that cannot be read changes nothing');
});

test('notes go to the groovebox as text', () => {
  const backend = fakeBackend();
  const host = connect(backend, () => {});
  host.send(noteMessage(36, 100, true));
  assert.deepEqual(backend.emitted.at(-1), [NOTE_EVENT, '{"note":36,"velocity":100,"on":true}']);
});

test('without a groovebox the screen is a silent preview', () => {
  const host = connect(undefined, () => assert.fail('no state can arrive'));
  assert.equal(host.silent, true);
  host.send(noteMessage(36, 100, true));
});
