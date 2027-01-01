// Keeps one version of a studio's script running: calls its hooks, and starts it again when one does not answer.
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { Worker } from 'node:worker_threads';

const workerFile = new URL('./script-worker.mjs', import.meta.url);
const again = 'The script was started again before this was answered.';
const stopped = 'There is no script running.';

/** Starts `code`, and answers once it has loaded. `say` is given what it prints, asks and suffers meanwhile. */
export async function runScript({ folder, code, cacheDir, hookLimit, seed, hostState, song, isRender, say }) {
  // Node says where in the source an error was only for code that it loaded from a file.
  await mkdir(cacheDir, { recursive: true });
  const place = await mkdtemp(join(cacheDir, 'script-'));
  const file = join(place, 'script.mjs');
  await writeFile(file, code);
  const removeFile = () => rm(place, { recursive: true, force: true });

  let worker, timer;
  let isProven = false; // it has answered a call since it was last started
  let settled; // while a restart is under way, when it is over
  let calls = new Map(); // by id, in the order they were made

  const tooSlow = what => `${what} did not answer within ${hookLimit} ms.`;
  const answerAll = error => {
    const unanswered = calls;
    calls = new Map();
    for (const { hook, resolve } of unanswered.values()) resolve({ error: { hook, ...error } });
  };
  const end = async () => {
    clearTimeout(timer);
    const ending = worker;
    worker = undefined;
    await ending?.terminate();
  };

  const start = () => new Promise((resolve, reject) => {
    const made = new Worker(workerFile, {
      workerData: { folder, file, hostState, seed, song, isRender }, execArgv: ['--enable-source-maps'], stdout: true, stderr: true,
    });
    worker = made;
    isProven = false;
    let isLoaded = false;
    const fail = message => end().then(() => reject(new Error(message)));
    const lose = message => {
      if (worker !== made) return undefined; // it is being stopped
      return isLoaded ? restart(undefined, message) : fail(message);
    };
    timer = setTimeout(() => fail(tooSlow('The script')), hookLimit);
    for (const stream of [made.stdout, made.stderr])
      stream.setEncoding('utf8').on('data', text => say({ log: text.replace(/\n$/, '') }));
    made.on('error', error => lose(error.message));
    made.on('exit', () => lose('The script ended itself.'));
    made.on('message', message => {
      if (worker !== made) return; // from a thread that is being stopped
      if (message.call) {
        say(message);
      } else if (message.loaded) {
        clearTimeout(timer);
        isLoaded = true;
        resolve();
      } else if (message.failed) {
        fail(message.failed);
      } else if (message.began) {
        const { hook } = calls.get(message.began);
        timer = setTimeout(() => restart(message.began, tooSlow(`The hook "${hook}"`)), hookLimit);
      } else {
        clearTimeout(timer);
        isProven = true;
        const { id, ...answer } = message;
        calls.get(id).resolve(answer);
        calls.delete(id);
      }
    });
  });

  /** Starts it anew after `message`, for which the call `id` is to blame if it is given. */
  const restart = (id, message) => {
    const ending = end();
    const guilty = calls.get(id);
    calls.delete(id);
    guilty?.resolve({ error: { hook: guilty.hook, message } });
    answerAll({ message: again, askAgain: true });
    settled = ending.then(async () => {
      // One that fails by itself before it has done anything would do so for ever.
      if (!guilty && !isProven) return say({ failed: { message } });
      try {
        await start();
        say({ restarted: { message } });
      } catch (error) {
        say({ failed: { message: error.message } });
      }
      return undefined;
    }).finally(() => { settled = undefined; });
  };

  await start().catch(async error => {
    await removeFile();
    throw error;
  });
  return {
    async call(id, hook, args) {
      if (settled) await settled;
      if (hook === 'song') [song] = args; // for when it is started again
      if (!worker) return { error: { hook, message: stopped } };
      return new Promise(resolve => {
        calls.set(id, { hook, resolve });
        worker.postMessage({ id, hook, args });
      });
    },
    /** What the script reads as `host()`. */
    show(state) {
      hostState = state;
      worker?.postMessage({ host: state });
    },
    /** With `askAgain`, what it has not answered is to be asked of the one that takes its place. */
    async end({ askAgain = false } = {}) {
      await settled;
      const ending = end();
      answerAll(askAgain ? { message: again, askAgain } : { message: stopped });
      await ending;
      await removeFile();
    },
  };
}
