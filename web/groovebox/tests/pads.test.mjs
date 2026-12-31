import assert from 'node:assert/strict';
import test from 'node:test';
import {
  PAD_COUNT, FIRST_NOTE, BANK_STEP, KEY_VELOCITY, MESSAGE_VERSION,
  padNotes, padRows, drumName, moveBank, velocityAt, padForCode, noteMessage, readState, createHeldNotes,
} from '../src/pads.mjs';

test('the lowest pad starts on note 36 and the pads rise from the bottom left', () => {
  assert.equal(PAD_COUNT, 16);
  assert.deepEqual(padNotes(FIRST_NOTE), Array.from({ length: 16 }, (_, pad) => 36 + pad));
  const rows = padRows(FIRST_NOTE);
  assert.deepEqual(rows.at(-1).map((pad) => pad.note), [36, 37, 38, 39], 'the bottom row is drawn last');
  assert.deepEqual(rows[0].map((pad) => pad.note), [48, 49, 50, 51]);
  assert.deepEqual(rows.at(-1).map((pad) => pad.number), [1, 2, 3, 4]);
});

test('a bank moves all pads by 16 notes', () => {
  assert.equal(moveBank(FIRST_NOTE, 1), FIRST_NOTE + BANK_STEP);
  assert.deepEqual(padNotes(moveBank(FIRST_NOTE, 1)).slice(0, 1).concat(padNotes(moveBank(FIRST_NOTE, 1)).at(-1)), [52, 67]);
  assert.equal(moveBank(FIRST_NOTE, -1), 20);
});

test('a bank move that would leave a pad outside 0 to 127 is refused', () => {
  assert.equal(moveBank(4, -1), 4);
  assert.equal(moveBank(100, 1), 100, 'pads would reach note 131');
  assert.equal(moveBank(96, 1), 112, 'the top pad lands exactly on 127');
});

test('lower on a pad is louder, between 1 and 127', () => {
  assert.equal(velocityAt(0), 1);
  assert.equal(velocityAt(1), 127);
  assert.equal(velocityAt(0.5), 64);
  assert.ok(velocityAt(0.9) > velocityAt(0.1));
  assert.equal(velocityAt(-3), 1);
  assert.equal(velocityAt(7), 127);
  assert.equal(velocityAt(Number.NaN), KEY_VELOCITY);
});

test('four rows of keys play the pads from the top row down, by where the key is', () => {
  assert.equal(padForCode('KeyZ'), 0);
  assert.equal(padForCode('KeyV'), 3);
  assert.equal(padForCode('KeyA'), 4);
  assert.equal(padForCode('KeyQ'), 8);
  assert.equal(padForCode('Digit1'), 12);
  assert.equal(padForCode('Digit4'), 15);
  assert.equal(padForCode('KeyP'), null);
  assert.equal(padForCode('ShiftLeft'), null);
  assert.equal(padForCode('Numpad1'), null);
  assert.equal(padForCode(undefined), null);
});

test('a note message carries key, velocity and whether it starts', () => {
  assert.equal(noteMessage(36, 100, true), '{"note":36,"velocity":100,"on":true}');
  assert.equal(noteMessage(36, 0, false), '{"note":36,"velocity":0,"on":false}');
});

test('a state message is read, and anything else is refused', () => {
  const state = readState(`{"groovebox":${MESSAGE_VERSION},"track":3,"playing":true,"recording":false}`);
  assert.deepEqual(state, { track: 3, playing: true, recording: false });
  assert.equal(readState('{"groovebox":99,"track":3,"playing":true,"recording":false}'), null, 'another version');
  assert.equal(readState('not json'), null);
  assert.equal(readState('{"groovebox":1,"track":"x","playing":true,"recording":false}'), null);
  assert.equal(readState('{"groovebox":1,"track":0,"playing":true,"recording":false}'), null);
  assert.equal(readState('null'), null);
});

test('a held pad plays once and every held note can be released', () => {
  const sent = [];
  const held = createHeldNotes((text) => sent.push(JSON.parse(text)));
  held.press('key:z', 36, 100);
  held.press('key:z', 36, 100);
  assert.equal(sent.length, 1, 'a repeating key starts its note once');
  held.press('pointer:1', 38, 90);
  assert.deepEqual(held.notes(), [36, 38]);
  held.release('key:z');
  assert.deepEqual(sent.at(-1), { note: 36, velocity: 0, on: false });
  held.release('key:z');
  assert.equal(sent.length, 3, 'releasing twice ends the note once');
  held.releaseAll();
  assert.deepEqual(sent.at(-1), { note: 38, velocity: 0, on: false });
  assert.deepEqual(held.notes(), []);
});

test('two sources on one pad keep its note until the last lets go', () => {
  const sent = [];
  const held = createHeldNotes((text) => sent.push(JSON.parse(text)));
  held.press('key:z', 36, 100);
  held.press('pointer:1', 36, 70);
  assert.equal(sent.length, 1);
  held.release('key:z');
  assert.equal(sent.length, 1, 'the pointer still holds it');
  held.release('pointer:1');
  assert.deepEqual(sent.at(-1), { note: 36, velocity: 0, on: false });
});

test('pads carry General MIDI drum names as a hint, and none where there is no name', () => {
  assert.equal(drumName(36), 'Kick');
  assert.equal(drumName(42), 'Closed hat');
  assert.equal(drumName(20), '');
  const bottom = padRows(FIRST_NOTE).at(-1);
  assert.deepEqual(bottom.map((pad) => pad.name), ['Kick', 'Side stick', 'Snare', 'Clap']);
  assert.deepEqual(bottom.map((pad) => pad.key), ['z', 'x', 'c', 'v']);
});
