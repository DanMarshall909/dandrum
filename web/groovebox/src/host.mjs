// The screen's side of the messages. Everything the groovebox and the screen say to each other
// passes through here as text; see README.md.
import { NOTE_EVENT, READY_EVENT, STATE_EVENT, readState } from './pads.mjs';

/** `backend` is JUCE's `window.__JUCE__.backend`, or undefined in an ordinary browser. */
export function connect(backend, onState) {
  if (!backend) return { silent: true, send() {} };
  backend.addEventListener(STATE_EVENT, (text) => {
    const state = typeof text === 'string' ? readState(text) : null;
    if (state) onState(state);
  });
  backend.emitEvent(READY_EVENT, '');
  return { silent: false, send: (text) => backend.emitEvent(NOTE_EVENT, text) };
}
