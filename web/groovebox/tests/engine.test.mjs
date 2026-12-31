import assert from 'node:assert/strict';
import test from 'node:test';
import {
  HEARTBEAT_MS, NOTE_HEARTBEAT_CALL, NOTE_OFF_CALL, NOTE_ON_CALL, STATE_CALL, STATE_CHANGED_EVENT, readState,
} from '../src/engine/contract.mjs';
import { createNativeEngine } from '../src/engine/native-engine.mjs';
import { selectEngine } from '../src/engine/select.mjs';

const STATE = { groovebox: 1, track: 2, playing: true, recording: false };
/** `answers[name]` is what the host answers a call with; a string is a refusal. */
function fakeBackend(answers = {}) {
  const listeners = new Map();
  const calls = [];
  return {
    calls,
    listeners,
    addEventListener: (name, listener) => { listeners.set(name, listener); return name; },
    removeEventListener: (name) => listeners.delete(name),
    getNativeFunction: (name) => (...args) => {
      calls.push([name, ...args]);
      return Promise.resolve(name in answers ? answers[name] : name === STATE_CALL ? STATE : undefined);
    },
  };
}
const settle = () => new Promise((resolve) => setImmediate(resolve));

test('a state is read only when it is one this page understands', () => {
  assert.deepEqual(readState(STATE), { track: 2, playing: true, recording: false });
  for (const wrong of [null, 'text', 7, {}, { ...STATE, groovebox: 2 }, { ...STATE, track: 0 }, { ...STATE, track: 1.5 },
    { ...STATE, playing: 'yes' }, { ...STATE, recording: undefined }])
    assert.equal(readState(wrong), null, JSON.stringify(wrong));
});

test('the engine calls for the state, and hears of changes', async () => {
  const backend = fakeBackend();
  const engine = createNativeEngine(backend, { heartbeatMs: 0 });
  const states = [];
  engine.onState((state) => states.push(state));
  assert.deepEqual(backend.calls, [[STATE_CALL]]);
  await settle();
  assert.deepEqual(states, [{ track: 2, playing: true, recording: false }]);
  backend.listeners.get(STATE_CHANGED_EVENT)({ ...STATE, track: 4 });
  backend.listeners.get(STATE_CHANGED_EVENT)('nonsense');
  assert.deepEqual(states.map((state) => state.track), [2, 4], 'a state that cannot be read changes nothing');
  const late = [];
  engine.onState((state) => late.push(state.track));
  assert.deepEqual(late, [4], 'a listener that comes late is told the state at once');
  assert.equal(engine.silent, false);
  engine.close();
});

test('notes reach the host with a velocity above 0 and up to 1', async () => {
  const backend = fakeBackend();
  const engine = createNativeEngine(backend, { heartbeatMs: 0 });
  engine.noteOn(36, 127);
  engine.noteOn(38, 64);
  await settle();
  engine.noteOff(36);
  await settle();
  assert.deepEqual(backend.calls.slice(1), [[NOTE_ON_CALL, 36, 1], [NOTE_ON_CALL, 38, 64 / 127], [NOTE_OFF_CALL, 36]]);
  await engine.releaseAll();
  assert.deepEqual(backend.calls.at(-1), [NOTE_OFF_CALL, 38]);
  engine.close();
});

test('a call the host refuses is reported with the host\'s reason', async () => {
  const errors = [];
  const backend = fakeBackend({ [NOTE_ON_CALL]: 'noteOn requires a note from 0 to 127' });
  const engine = createNativeEngine(backend, { heartbeatMs: 0, onError: (error) => errors.push(error.message) });
  engine.noteOn(36, 100);
  await settle();
  assert.deepEqual(errors, ['noteOn requires a note from 0 to 127']);
  engine.close();
});

/** A clock a test moves by hand, so the heartbeat needs no waiting and no particular Node version. */
function handClock() {
  const running = new Map();
  let now = 0, next = 0;
  return {
    setInterval(run, every) { running.set(next += 1, { run, every, due: now + every }); return next; },
    clearInterval(id) { running.delete(id); },
    tick(ms) {
      for (const end = now + ms; now < end;) {
        now += 1;
        for (const timer of [...running.values()]) if (timer.due === now) { timer.due += timer.every; timer.run(); }
      }
    },
  };
}

test('while a note is held the engine sends a heartbeat each second, and none otherwise', async () => {
  const clock = handClock();
  const backend = fakeBackend();
  const engine = createNativeEngine(backend, { timers: clock });
  const heartbeats = () => backend.calls.filter(([name]) => name === NOTE_HEARTBEAT_CALL).length;
  clock.tick(HEARTBEAT_MS * 3);
  assert.equal(heartbeats(), 0, 'with nothing held there is nothing to keep alive');
  engine.noteOn(36, 100);
  await settle();
  clock.tick(HEARTBEAT_MS);
  await settle();
  clock.tick(HEARTBEAT_MS);
  await settle();
  assert.equal(heartbeats(), 2);
  engine.close();
  await settle();
  assert.deepEqual(backend.calls.at(-1), [NOTE_OFF_CALL, 36], 'closing ends what was held');
  const after = backend.calls.length;
  clock.tick(HEARTBEAT_MS * 3);
  assert.equal(backend.calls.length, after, 'and stops the heartbeat');
  assert.equal(backend.listeners.has(STATE_CHANGED_EVENT), false, 'and stops listening');
});

test('the host is found as Trigger\'s pages find theirs', () => {
  const juce = fakeBackend(), free = fakeBackend();
  const underJuce = selectEngine({ __JUCE__: { backend: juce } }, { heartbeatMs: 0 });
  assert.equal(underJuce.silent, false);
  assert.deepEqual(juce.calls, [[STATE_CALL]]);
  const both = selectEngine({ __JUCE__: { backend: fakeBackend() },
    __DANDRUM__: { protocolVersion: 1, backendId: 'juce-free', backend: free } }, { heartbeatMs: 0 });
  assert.deepEqual(free.calls, [[STATE_CALL]], 'the host without JUCE comes first, as in Trigger');
  assert.throws(() => selectEngine({ __DANDRUM__: { protocolVersion: 2, backendId: 'x', backend: free } }),
    /Unsupported native transport protocol version/);
  underJuce.close();
  both.close();
});

test('with no host the engine is a silent preview of the same shape', async () => {
  for (const scope of [{}, undefined, { __JUCE__: { backend: { addEventListener() {}, emitEvent() {} } } }]) {
    const engine = selectEngine(scope);
    assert.equal(engine.silent, true);
    engine.noteOn(36, 100);
    engine.noteOff(36);
    await engine.releaseAll();
    engine.onState(() => assert.fail('a silent engine has no state to tell'))();
    engine.close();
  }
});
