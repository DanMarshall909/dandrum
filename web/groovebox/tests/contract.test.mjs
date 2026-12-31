// The two sides of the screen contract are written twice, in C++ and here. This keeps them equal.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import {
  HEARTBEAT_MS, NOTE_HEARTBEAT_CALL, NOTE_OFF_CALL, NOTE_ON_CALL, STATE_CALL, STATE_CHANGED_EVENT, STATE_VERSION,
  readState,
} from '../src/engine/contract.mjs';

const header = ['groovebox/GrooveboxScreen.h', 'juce-web/ScreenNotes.h']
  .map((path) => readFileSync(new URL(`../../../src/${path}`, import.meta.url), 'utf8')).join('\n');
function constant(name) {
  const found = header.match(new RegExp(`constexpr [a-z* ]+\\b${name} = "?([^";]+)"?;`));
  assert.ok(found, `GrooveboxScreen.h or ScreenNotes.h should define ${name}`);
  return found[1];
}

test('the calls and the event have the groovebox\'s names', () => {
  assert.equal(NOTE_ON_CALL, constant('noteOnCall'));
  assert.equal(NOTE_OFF_CALL, constant('noteOffCall'));
  assert.equal(NOTE_HEARTBEAT_CALL, constant('noteHeartbeatCall'));
  assert.equal(STATE_CALL, constant('stateCall'));
  assert.equal(STATE_CHANGED_EVENT, constant('stateChangedEvent'));
});

test('the note calls are the ones the shared note client makes', () => {
  const client = readFileSync(new URL('../../tb303/src/note-audition.mjs', import.meta.url), 'utf8');
  for (const call of [NOTE_ON_CALL, NOTE_OFF_CALL, NOTE_HEARTBEAT_CALL])
    assert.ok(client.includes(`'${call}'`), `note-audition.mjs should call ${call}`);
});

test('the version and the names inside a state are the groovebox\'s', () => {
  assert.equal(String(STATE_VERSION), constant('version'));
  const state = { [constant('versionKey')]: STATE_VERSION, [constant('trackKey')]: 2,
    [constant('playingKey')]: true, [constant('recordingKey')]: false };
  assert.deepEqual(readState(state), { track: 2, playing: true, recording: false });
});

test('the page\'s heartbeat comes at least twice within the groovebox\'s lease', () => {
  assert.ok(HEARTBEAT_MS * 2 <= Number(constant('noteLeaseMilliseconds')),
    'one lost heartbeat should not end a held note');
});
