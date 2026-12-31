// Finds the host the way every Dandrum page does: `window.__DANDRUM__` (the host without JUCE),
// else `window.__JUCE__.backend` (a JUCE browser), else none, which is the silent preview.
import { selectNativeTransport } from '../../../trigger/engine/native-transport.mjs';
import { createNativeEngine } from './native-engine.mjs';
import { createSilentEngine } from './silent-engine.mjs';

export function selectEngine(scope = globalThis.window, options = {}) {
  const transport = selectNativeTransport(scope);
  return transport ? createNativeEngine(transport.backend, options) : createSilentEngine();
}
