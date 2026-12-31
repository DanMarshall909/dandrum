// Runs the built page (dist/) in a simulated browser: what a person sees and what the product is asked.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test, { afterEach } from 'node:test';
import { createRequire } from 'node:module';

import { HEARTBEAT_MILLISECONDS, NOTE, PRODUCT_GLOBAL, UNKNOWN_PRODUCT, VELOCITY } from '../src/product-screen.mjs';

// jsdom comes from this package when it is installed, and otherwise from web/sampler, whose packages
// Dandrum's configure step already requires. So `ctest` needs no install of its own here.
function load(name) {
  for (const from of ['../package.json', '../../../../web/sampler/package.json']) {
    try { return createRequire(new URL(from, import.meta.url))(name); } catch { /* try the next */ }
  }
  throw new Error(`${name} is not installed: run npm ci --prefix web/sampler from the repository root`);
}
const { JSDOM } = load('jsdom');
const script = readFileSync(new URL('../dist/app.js', import.meta.url), 'utf8');
const details = { name: 'bright-keys', title: 'Bright Keys', kind: 'instrument', controls: ['level'] };

const opened = [];
afterEach(() => { for (const window of opened.splice(0)) window.close(); });

/** More than the tasks React chains for a render with effects; each costs nothing when idle. */
const TURNS_TO_SETTLE = 12;
async function settle(window) {
  for (let turn = 0; turn < TURNS_TO_SETTLE; turn += 1) await new Promise(resolve => window.setTimeout(resolve, 0));
}

/** Opens the built page. With `host`, a JUCE browser's backend is there, answering from `host` and recording each call. */
async function openPage({ product = details, host = null } = {}) {
  const dom = new JSDOM('<!doctype html><html><body><div id="root"></div></body></html>', { runScripts: 'outside-only', pretendToBeVisual: true });
  const { window } = dom;
  opened.push(window);
  const calls = [];
  const listeners = new Map();
  window.TextEncoder = TextEncoder; // every browser has one; jsdom leaves it out
  // What crosses into the page is the page's own kind of object, as from a web view.
  const intoPage = value => window.JSON.parse(JSON.stringify(value));
  if (product) window[PRODUCT_GLOBAL] = intoPage(product);
  if (host) {
    window.__JUCE__ = { backend: {
      getNativeFunction: name => async (...args) => {
        calls.push(JSON.parse(JSON.stringify([name, ...args])));
        return intoPage({ ok: true, result: host[name] ? host[name](...args) : {} });
      },
      addEventListener: (name, listener) => { listeners.set(name, listener); return name; },
      removeEventListener: name => { listeners.delete(name); },
    } };
  }
  const warnings = [];
  window.console.warn = (...args) => warnings.push(args.join(' '));
  window.eval(script);
  await settle(window);
  const find = selector => window.document.querySelector(selector);
  const pointer = (type, element) => element.dispatchEvent(new window.MouseEvent(type, { bubbles: true }));
  return { window, calls, warnings, find, pointer, emit: (name, payload) => listeners.get(name)?.(intoPage(payload)), settle: () => settle(window) };
}

const level = { normalised: 0.25, value: 0.25, text: '0.250' };
const product = {
  getState: () => ({ title: 'Bright Keys', kind: 'instrument', ready: true, error: '' }),
  getControl: () => level,
  setControl: ({ normalised }) => ({ normalised, value: normalised, text: normalised.toFixed(3) }),
};

test('in a browser by itself the page says it is a silent preview, and its key and controls do not fail', async () => {
  const page = await openPage();
  assert.equal(page.find('h1').textContent, 'Bright Keys');
  assert.equal(page.window.document.title, 'Bright Keys');
  assert.equal(page.find('[role=status]').textContent, 'Silent preview: no product is connected, so this page makes no sound.');
  const key = page.find('button.key');
  page.pointer('pointerdown', key);
  await page.settle();
  assert.equal(key.getAttribute('aria-pressed'), 'true');
  page.pointer('pointerup', key);
  await page.settle();
  assert.equal(key.getAttribute('aria-pressed'), 'false');
  assert.equal(page.find('.control-name').textContent, 'level');
  assert.equal(page.find('.control-value').textContent, '50%');
  assert.deepEqual(page.warnings, [], 'nothing the page did was refused');
});

test('built files opened with no product details still show a page', async () => {
  const page = await openPage({ product: null });
  assert.equal(page.find('h1').textContent, UNKNOWN_PRODUCT.title);
  assert.equal(page.find('.controls'), null);
});

test('shown by a product, the page says it is connected and plays a note through it', async () => {
  const page = await openPage({ host: { ...product, getState: () => ({ title: 'Bright Keys Mk II', kind: 'instrument', ready: true, error: '' }) } });
  assert.equal(page.find('h1').textContent, 'Bright Keys Mk II', 'the title is the product\'s own');
  assert.equal(page.find('[role=status]').textContent, 'Connected to the product.');
  const key = page.find('button.key');
  page.pointer('pointerdown', key);
  await new Promise(resolve => page.window.setTimeout(resolve, HEARTBEAT_MILLISECONDS + 100));
  page.pointer('pointerup', key);
  await page.settle();
  const notes = page.calls.filter(call => call[0].startsWith('note'));
  assert.deepEqual(notes, [['noteOn', { note: NOTE, velocity: VELOCITY }], ['noteHeartbeat', {}], ['noteOff', { note: NOTE }]]);
});

test('a key held as the pointer leaves it, or as the page is hidden, ends its note', async () => {
  const page = await openPage({ host: product });
  const key = page.find('button.key');
  const noteCalls = () => page.calls.filter(call => call[0].startsWith('note')).map(call => call[0]);
  page.pointer('pointerdown', key);
  page.pointer('pointerout', key); // React's pointerleave is made from the browser's pointerout
  await page.settle();
  assert.deepEqual(noteCalls(), ['noteOn', 'noteOff']);
  page.pointer('pointerdown', key);
  page.window.dispatchEvent(new page.window.Event('pagehide'));
  await page.settle();
  assert.deepEqual(noteCalls(), ['noteOn', 'noteOff', 'noteOn', 'noteOff']);
  assert.equal(key.getAttribute('aria-pressed'), 'false');
});

test('a control from the product\'s details is drawn, moved through the product, and follows the host', async () => {
  const page = await openPage({ host: product });
  assert.deepEqual(page.calls.filter(call => call[0] === 'getControl'), [['getControl', { name: 'level' }]]);
  const slider = page.find('.control input');
  assert.equal(slider.value, '250');
  assert.equal(page.find('.control-value').textContent, '0.250');

  // React reads a changed input through the element's own value setter.
  Object.getOwnPropertyDescriptor(page.window.HTMLInputElement.prototype, 'value').set.call(slider, '750');
  slider.dispatchEvent(new page.window.Event('input', { bubbles: true }));
  await page.settle();
  assert.deepEqual(page.calls.filter(call => call[0] === 'setControl'), [['setControl', { name: 'level', normalised: 0.75 }]]);
  assert.equal(page.find('.control-value').textContent, '0.750');

  page.emit('controlChanged', { name: 'level', normalised: 0.5, value: 0.5, text: '0.500' });
  await page.settle();
  assert.equal(slider.value, '500', 'a control the host moved is shown where it now is');
  assert.equal(page.find('.control-value').textContent, '0.500');
});

test('an effect is shown without a key, and a product that is not ready says why', async () => {
  const effect = await openPage({ product: { ...details, kind: 'effect' } });
  assert.equal(effect.find('button.key'), null);
  assert.equal(effect.find('.no-notes').textContent, 'An effect has no notes to play: it changes the sound sent through it.');
  const unready = await openPage({ host: { ...product, getState: () => ({ title: 'Bright Keys', kind: 'instrument', ready: false, error: 'patch.yaml: no output' }) } });
  assert.equal(unready.find('[role=status]').textContent, 'Not connected: patch.yaml: no output');
});
