// Runs the built page (dist/) in a simulated browser: what the app shows, not only its rules.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { createRequire } from 'node:module';

// jsdom comes from this package when it is installed, and otherwise from web/sampler, whose
// packages the CMake configure step already requires. So `ctest` needs no install of its own here.
function load(name) {
  for (const from of ['../package.json', '../../sampler/package.json']) {
    try { return createRequire(new URL(from, import.meta.url))(name); } catch { /* try the next */ }
  }
  throw new Error(`${name} is not installed: run npm ci --prefix web/sampler from the repository root`);
}
const { JSDOM } = load('jsdom');
import { NOTE_EVENT, READY_EVENT, STATE_EVENT } from '../src/pads.mjs';

const script = readFileSync(new URL('../dist/app.js', import.meta.url), 'utf8');

async function openPage(withGroovebox) {
  const dom = new JSDOM('<!doctype html><html><body><div id="root"></div></body></html>',
    { runScripts: 'outside-only', pretendToBeVisual: true });
  const { window } = dom;
  const listeners = new Map();
  const emitted = [];
  if (withGroovebox)
    window.__JUCE__ = { backend: {
      addEventListener: (name, listener) => listeners.set(name, listener),
      emitEvent: (name, payload) => emitted.push([name, payload]),
    } };
  window.eval(script);
  const settle = () => new Promise((resolve) => window.setTimeout(resolve, 20));
  await settle();
  const pads = () => [...window.document.querySelectorAll('.pad')];
  const padFor = (note) => pads().find((pad) => pad.getAttribute('aria-label').includes(`note ${note}`));
  const pointer = (type, element, clientY) => {
    element.getBoundingClientRect = () => ({ top: 100, height: 100, left: 0, width: 100 });
    element.setPointerCapture = () => {}; // jsdom has none; browsers do
    element.dispatchEvent(new window.MouseEvent(type, { bubbles: true, clientY }));
    return settle();
  };
  /** `code` says which key, as on a keyboard; `typed` is what it types, which Shift changes. */
  const key = (type, code, { repeat = false, typed = code } = {}) => {
    window.dispatchEvent(new window.KeyboardEvent(type, { code, key: typed, bubbles: true, repeat }));
    return settle();
  };
  const notes = () => emitted.filter(([name]) => name === NOTE_EVENT).map(([, text]) => JSON.parse(text));
  const deliver = (text) => { listeners.get(STATE_EVENT)(text); return settle(); };
  return { window, emitted, pads, padFor, pointer, key, notes, deliver, text: () => window.document.body.textContent };
}

test('the page shows 16 pads from note 36, lowest at the bottom left', async () => {
  const page = await openPage(true);
  assert.equal(page.pads().length, 16);
  const labels = page.pads().map((pad) => pad.getAttribute('aria-label'));
  assert.equal(labels.at(-4), 'Pad 1, note 36, Kick', 'the bottom row is drawn last and starts with the lowest pad');
  assert.equal(labels[0], 'Pad 13, note 48, High-mid tom');
  assert.equal(labels[3], 'Pad 16, note 51, Ride');
});

test('pressing the lowest pad starts note 36 and releasing it ends the note', async () => {
  const page = await openPage(true);
  await page.pointer('pointerdown', page.padFor(36), 150);
  assert.deepEqual(page.notes(), [{ note: 36, velocity: 64, on: true }]);
  assert.ok(page.padFor(36).className.includes('pad-down'), 'a held pad is lit');
  await page.pointer('pointerup', page.padFor(36), 150);
  assert.deepEqual(page.notes().at(-1), { note: 36, velocity: 0, on: false });
  assert.ok(!page.padFor(36).className.includes('pad-down'));
});

test('a press near the bottom edge is louder than one near the top', async () => {
  const page = await openPage(true);
  await page.pointer('pointerdown', page.padFor(38), 198);
  await page.pointer('pointerup', page.padFor(38), 198);
  await page.pointer('pointerdown', page.padFor(38), 102);
  const [low, , high] = page.notes();
  assert.ok(low.velocity > high.velocity, `${low.velocity} should exceed ${high.velocity}`);
  assert.ok(high.velocity >= 1 && low.velocity <= 127);
});

test('the bank control moves the pads 16 notes and stops at the ends', async () => {
  const page = await openPage(true);
  const [lower, higher] = [...page.window.document.querySelectorAll('.pads-bank button')];
  higher.click();
  await page.key('keyup', 'None');
  assert.ok(page.padFor(52) && page.padFor(67) && !page.padFor(36), 'the pads now show notes 52 to 67');
  await page.key('keydown', 'KeyZ');
  await page.key('keyup', 'KeyZ');
  await page.pointer('pointerdown', page.padFor(67), 150);
  assert.deepEqual(page.notes().filter((note) => note.on).map((note) => note.note), [52, 67],
    'and play them, from the keys and from the pads');
  await page.pointer('pointerup', page.padFor(67), 150);
  for (let presses = 0; presses < 10; presses += 1) lower.click();
  await page.key('keyup', 'None');
  assert.ok(page.padFor(4) && page.padFor(19), 'the lowest bank is notes 4 to 19');
  assert.equal(lower.disabled, true, 'and it cannot go lower');
});

test('the Z key plays the lowest pad once however long it is held', async () => {
  const page = await openPage(true);
  await page.key('keydown', 'KeyZ');
  await page.key('keydown', 'KeyZ', { repeat: true });
  await page.key('keydown', 'KeyZ', { repeat: true });
  assert.deepEqual(page.notes(), [{ note: 36, velocity: 100, on: true }]);
  await page.key('keyup', 'KeyZ');
  assert.deepEqual(page.notes().at(-1), { note: 36, velocity: 0, on: false });
  await page.key('keydown', 'Digit4');
  assert.equal(page.notes().at(-1).note, 51, 'the top row of keys plays the top row of pads');
});

test('a key whose Shift changes while it is held still ends its note', async () => {
  const page = await openPage(true);
  await page.key('keydown', 'Digit1', { typed: '1' });
  await page.key('keydown', 'ShiftLeft', { typed: 'Shift' });
  await page.key('keyup', 'Digit1', { typed: '!' });
  assert.deepEqual(page.notes(), [{ note: 48, velocity: 100, on: true }, { note: 48, velocity: 0, on: false }]);
  assert.ok(!page.padFor(48).className.includes('pad-down'));
});

test('a key held across a bank change plays nothing until it is pressed again', async () => {
  const page = await openPage(true);
  await page.key('keydown', 'KeyZ');
  page.window.document.querySelectorAll('.pads-bank button')[1].click();
  await page.key('keydown', 'KeyZ', { repeat: true });
  assert.deepEqual(page.notes(), [{ note: 36, velocity: 100, on: true }, { note: 36, velocity: 0, on: false }]);
  await page.key('keyup', 'KeyZ');
  await page.key('keydown', 'KeyZ');
  assert.deepEqual(page.notes().at(-1), { note: 52, velocity: 100, on: true });
});

test('a held pad is released when the window loses the keyboard', async () => {
  const page = await openPage(true);
  await page.key('keydown', 'KeyX');
  page.window.dispatchEvent(new page.window.Event('blur'));
  assert.deepEqual(page.notes().at(-1), { note: 37, velocity: 0, on: false });
});

test('the page asks for the state and shows the selected track', async () => {
  const page = await openPage(true);
  assert.deepEqual(page.emitted[0], [READY_EVENT, '']);
  await page.deliver('{"groovebox":1,"track":3,"playing":true,"recording":true}');
  assert.match(page.text(), /Track 3/);
  assert.match(page.text(), /REC/);
  assert.match(page.text(), /PLAY/);
  await page.deliver('{"groovebox":1,"track":5,"playing":false,"recording":false}');
  assert.match(page.text(), /Track 5/);
  assert.doesNotMatch(page.text(), /REC/);
});

test('without a groovebox the page is a silent preview whose pads still respond', async () => {
  const page = await openPage(false);
  assert.equal(page.pads().length, 16);
  assert.match(page.text(), /Silent preview/);
  await page.pointer('pointerdown', page.padFor(36), 150);
  assert.ok(page.padFor(36).className.includes('pad-down'));
});

test('with a groovebox the page does not call itself silent', async () => {
  const page = await openPage(true);
  assert.doesNotMatch(page.text(), /Silent preview/);
});
