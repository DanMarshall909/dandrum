// A page's line to the host: what the host shows, and what the page asks of it. The server gives a page the state it
// starts with in its HTML, so that the first thing drawn is right.
import type { HostState, Plain } from './index.ts';

/** What every open page is shown. */
export interface Shown {
  /** What the script published last, or null. */
  readonly script: Plain;
  readonly host: HostState | null;
  /** The last mistake, until a change is applied. */
  readonly problem: string | null;
}

interface Hot {
  on(event: string, hear: (data: Plain) => void): void;
  send(event: string, data?: Plain): void;
}

const hot = (import.meta as unknown as { hot?: Hot }).hot;
let shown = (globalThis as { dandrumStudio?: Shown }).dandrumStudio ?? { script: null, host: null, problem: null };
const listeners = new Set<() => void>();
const waiting = new Map<number, { resolve(result: Plain): void; reject(error: Error): void }>();
let lastRequest = 0;

function need(): Hot {
  if (!hot) throw new Error('This is for a page of a studio. The script calls the functions of "@dandrum/studio".');
  return hot;
}

hot?.on('studio:shown', (changed: Partial<Shown>) => {
  shown = { ...shown, ...changed };
  for (const listener of [...listeners]) listener();
});
hot?.on('studio:answer', ({ id, result, error }) => {
  const asked = waiting.get(id);
  waiting.delete(id);
  if (error) asked?.reject(new Error(error.message));
  else asked?.resolve(result);
});
hot?.send('studio:hello'); // for what changed since the HTML was made

export const current = (): Shown => shown;

/** Calls `listener` after each change, until the function it gives back is called. */
export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export function request<T = Plain>(name: string, value?: Plain): Promise<T> {
  const id = ++lastRequest;
  return new Promise((resolve, reject) => {
    waiting.set(id, { resolve, reject });
    need().send('studio:request', { id, name, value });
  });
}

export const ask = (name: string, ...args: Plain[]): void => need().send('studio:ask', { name, args });
