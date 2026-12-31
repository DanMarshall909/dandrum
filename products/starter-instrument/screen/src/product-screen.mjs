// The page's side of a product: finds the product that is showing the page, or stands in for it in silence,
// and holds what the page does that is not drawing. `Screen.tsx` draws; `main.tsx` joins the two.
import { createBindings } from '../../generated/bindings.mjs';
import { createSilentBindings } from '../../generated/silent-bindings.mjs';

/** Where `public/product.js`, generated from product.json, puts the product's details. */
export const PRODUCT_GLOBAL = '__DANDRUM_PRODUCT__';
/** What the page shows when it has no details, as when its built files are opened alone. */
export const UNKNOWN_PRODUCT = Object.freeze({ name: '', title: 'Dandrum product', kind: 'instrument', controls: Object.freeze([]) });
export const EFFECT_KIND = 'effect';
/** The note the page's key plays. A voice's note is a ratio of 1 at note 60. */
export const NOTE = 60;
export const VELOCITY = 0.8;
/** A held note ends when the product has heard nothing for two seconds, so the page says it is there each second. */
export const HEARTBEAT_MILLISECONDS = 1000;
/** Where a control stands in the silent preview before it is moved. */
export const SILENT_CONTROL_PLACE = 0.5;

export const connection = Object.freeze({ silent: 'silent', connecting: 'connecting', connected: 'connected', failed: 'failed' });

export function productDetails(scope) {
  const given = scope?.[PRODUCT_GLOBAL];
  const details = { ...UNKNOWN_PRODUCT, ...(given && typeof given === 'object' ? given : {}) };
  return { ...details, controls: Array.isArray(details.controls) ? details.controls.filter(name => typeof name === 'string') : [] };
}

/** A product that makes no sound: it remembers where each control was put and answers as a product would. */
export function silentProduct(details) {
  const places = new Map();
  const described = normalised => ({ normalised, value: normalised, text: `${Math.round(normalised * 100)}%` });
  return {
    getState: () => ({ title: details.title, kind: details.kind, ready: true, error: '' }),
    getControl: ({ name }) => described(places.get(name) ?? SILENT_CONTROL_PLACE),
    setControl: ({ name, normalised }) => {
      places.set(name, normalised);
      return described(normalised);
    },
  };
}

/** The product showing this page, or the silent stand-in when the page is open in a browser by itself. */
export function connect(scope, details, options = {}) {
  const backend = scope?.__JUCE__?.backend;
  if (backend && typeof backend.getNativeFunction === 'function')
    return { silent: false, bindings: createBindings(backend, options) };
  return { silent: true, bindings: createSilentBindings(silentProduct(details)) };
}

/** Whether the product has notes to play. An effect changes the sound sent through it and has none. */
export const playsNotes = details => details.kind !== EFFECT_KIND;

/**
 * One key. While it is held the product is told each second that the page is still there; a page that stops
 * answering therefore loses its note.
 */
export function createNoteKey(bindings, { note = NOTE, velocity = VELOCITY, timers = globalThis, onError = (/** @type {unknown} */ _error) => {} } = {}) {
  let heartbeat = null;
  const quietly = promise => { promise.catch(onError); };
  return {
    get held() { return heartbeat !== null; },
    press() {
      if (heartbeat !== null) return;
      quietly(bindings.noteOn({ note, velocity }));
      heartbeat = timers.setInterval(() => quietly(bindings.noteHeartbeat()), HEARTBEAT_MILLISECONDS);
    },
    release() {
      if (heartbeat === null) return;
      timers.clearInterval(heartbeat);
      heartbeat = null;
      quietly(bindings.noteOff({ note }));
    },
  };
}

/** What the page shows of the product's state: whether it is there and ready, and under what title. */
export async function readConnection(bindings, details, silent) {
  try {
    const state = await bindings.getState();
    if (silent) return { status: connection.silent, title: state.title, detail: '' };
    return state.ready ? { status: connection.connected, title: state.title, detail: '' }
      : { status: connection.failed, title: state.title, detail: state.error };
  } catch (error) {
    return { status: connection.failed, title: details.title, detail: error.message };
  }
}

/** A control as the page shows it. `problem` says why a control cannot be shown, as when the patch has no such port. */
export async function readControl(bindings, name) {
  try {
    return { name, ...(await bindings.getControl({ name })), problem: '' };
  } catch (error) {
    return { name, normalised: 0, value: 0, text: '', problem: error.message };
  }
}

export async function moveControl(bindings, name, normalised) {
  try {
    return { name, ...(await bindings.setControl({ name, normalised })), problem: '' };
  } catch (error) {
    return { name, normalised, value: 0, text: '', problem: error.message };
  }
}
