// Runs a studio's script on a thread of its own, so that one that never returns can be stopped.
import { relative } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parentPort, workerData } from 'node:worker_threads';
import { hostKey, hookNames } from '../api/host.mjs';
import { openData } from './studio-data.mjs';

// Numbers that look random and are the same for the same seed (mulberry32).
let randomState = workerData.seed;
function random() {
  randomState = (randomState + 0x6d2b79f5) | 0;
  let mixed = Math.imul(randomState ^ (randomState >>> 15), 1 | randomState);
  mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
  return ((mixed ^ (mixed >>> 14)) >>> 0) / 2 ** 32;
}

let hostState = workerData.hostState;
const plain = value => JSON.parse(JSON.stringify(value ?? null));
const data = openData(workerData);
globalThis[hostKey] = {
  random,
  read: name => data.read(name),
  write: (name, value) => void data.write(name, plain(value)),
  ask: (name, ...args) => void parentPort.postMessage({ call: { name, args: args.map(plain) } }),
  state: () => {
    if (!hostState) throw new Error('The host is not known while the script loads. Ask for it from a hook.');
    return hostState;
  },
};

// The first place in the script, as `script/main.ts:3:12`, stands in for a stack of this program's own lines.
function explain(error) {
  const message = error instanceof Error ? error.message : String(error);
  const place = /(?:file:\/\/)?(\/[^\s()]+:\d+:\d+)\)?$/m;
  const line = String(error?.stack ?? '').split('\n').find(text => text.includes(workerData.folder) && place.test(text));
  return line ? `${relative(workerData.folder, place.exec(line)[1])}: ${message}` : message;
}

function checkHooks(hooks) {
  if (typeof hooks !== 'object' || hooks === null)
    throw new Error('The script gives the host no hooks. End it with `export default studio({ … })`.');
  for (const name of Object.keys(hooks))
    if (!hookNames.includes(name)) throw new Error(`There is no hook "${name}". The hooks are: ${hookNames.join(', ')}.`);
  return hooks;
}

async function request(requests = {}, [name, value]) {
  if (!Object.hasOwn(requests, name))
    throw new Error(`The script has no request "${name}". Its requests are: ${Object.keys(requests).join(', ') || 'none'}.`);
  return requests[name](value);
}

/** Gives the script a data file that was saved, and says whether it was its own or of no concern to it. */
async function giveData(file) {
  const changed = data.changed(file);
  if (!changed) return { isOwn: true };
  await hooks.data?.(changed.name, changed.data);
  return { isOwn: false };
}

async function answer(hook, args) {
  if (hook === 'request') return request(hooks.requests, args);
  if (hook === 'data') return giveData(...args);
  if (hook === 'song') data.openSong(...args);
  return hooks[hook]?.(...args);
}

let hooks;
try {
  hooks = checkHooks((await import(pathToFileURL(workerData.file).href)).default);
  parentPort.postMessage({ loaded: true });
} catch (error) {
  parentPort.postMessage({ failed: explain(error) });
}

// One call is finished before the next begins, so that a script need not guard against itself.
let last = Promise.resolve();
parentPort.on('message', ({ id, hook, args, host }) => {
  if (host) {
    hostState = host;
    return;
  }
  last = last.then(async () => {
    parentPort.postMessage({ began: id });
    try {
      const result = await answer(hook, args);
      parentPort.postMessage({ id, result: plain(result) ?? undefined });
    } catch (error) {
      parentPort.postMessage({ id, error: { hook, message: explain(error) } });
    }
  });
});
