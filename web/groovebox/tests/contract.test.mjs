// The two sides of the screen messages are written twice, in C++ and here. This keeps them equal.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { MESSAGE_VERSION, NOTE_EVENT, READY_EVENT, STATE_EVENT, noteMessage, readState } from '../src/pads.mjs';

const header = readFileSync(new URL('../../../src/groovebox/GrooveboxScreen.h', import.meta.url), 'utf8');
function constant(name) {
  const found = header.match(new RegExp(`constexpr [a-z* ]+\\b${name} = "?([^";]+)"?;`));
  assert.ok(found, `GrooveboxScreen.h should define ${name}`);
  return found[1];
}

test('the event names are the groovebox\'s', () => {
  assert.equal(STATE_EVENT, constant('stateEvent'));
  assert.equal(NOTE_EVENT, constant('noteEvent'));
  assert.equal(READY_EVENT, constant('readyEvent'));
});

test('the version and the names inside the messages are the groovebox\'s', () => {
  assert.equal(String(MESSAGE_VERSION), constant('version'));
  assert.deepEqual(Object.keys(JSON.parse(noteMessage(36, 100, true))),
    [constant('noteKey'), constant('velocityKey'), constant('onKey')]);
  const state = { [constant('versionKey')]: MESSAGE_VERSION, [constant('trackKey')]: 2,
    [constant('playingKey')]: true, [constant('recordingKey')]: false };
  assert.deepEqual(readState(JSON.stringify(state)), { track: 2, playing: true, recording: false });
});
