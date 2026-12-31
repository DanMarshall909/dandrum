// The engine behind the pads when a host is there. It speaks to `backend`, the shape
// `selectNativeTransport` hands over: `getNativeFunction(name)(...args)` gives a promise of the
// host's answer, and `addEventListener(event, listener)` delivers its events.
import { createNoteAudition } from '../../../tb303/src/note-audition.mjs';
import {
  HEARTBEAT_MS, STATE_CALL, STATE_CHANGED_EVENT, readState,
} from './contract.mjs';
import { LOUDEST } from '../pads.mjs';

/**
 * `onError` hears of every call the host refuses or that fails. `timers` is the clock the
 * heartbeat runs on, which a test replaces.
 * Velocities are MIDI's 1 to 127 here, as in Trigger's engine; the host takes them above 0 and up to 1.
 */
export function createNativeEngine(backend, { heartbeatMs = HEARTBEAT_MS, onError = () => {}, timers = globalThis } = {}) {
  const listeners = new Set();
  let closed = false;
  let state = null;

  // A JUCE host answers a refused call with a string saying why, and a taken one with a value or nothing.
  const invoke = async (name, ...args) => {
    const answer = await backend.getNativeFunction(name)(...args);
    if (typeof answer === 'string') throw new Error(answer);
    return answer;
  };
  const notes = createNoteAudition(invoke, onError);

  const receive = (value) => {
    const read = readState(value);
    if (!read || closed) return;
    state = read;
    for (const listener of [...listeners]) listener(read);
  };
  const subscription = backend.addEventListener(STATE_CHANGED_EVENT, receive);
  invoke(STATE_CALL).then(receive, onError);
  const heartbeat = heartbeatMs > 0 ? timers.setInterval(() => void notes.keepAlive(), heartbeatMs) : null;

  return {
    silent: false,
    noteOn(note, velocity) { if (!closed) void notes.press(note, velocity / LOUDEST); },
    noteOff(note) { void notes.release(note); },
    releaseAll() { return notes.releaseAll(); },
    /** Tells `listener` the state now, if it is known, and whenever it changes. Returns how to stop. */
    onState(listener) {
      listeners.add(listener);
      if (state) listener(state);
      return () => listeners.delete(listener);
    },
    close() {
      if (closed) return;
      closed = true;
      if (heartbeat !== null) timers.clearInterval(heartbeat);
      backend.removeEventListener?.(subscription);
      listeners.clear();
      void notes.releaseAll();
    },
  };
}

