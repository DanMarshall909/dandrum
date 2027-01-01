// Keeps one version of a studio's script running: calls its hooks, and starts it again when one does not answer.
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { Worker } from 'node:worker_threads';

const workerFile = new URL('./script-worker.mjs', import.meta.url);
const again = 'The script was started again before this was answered.';
const stopped = 'There is no script running.';

/** Starts `code`, and answers once it has loaded. `say` is given what it prints, asks and suffers meanwhile. */
export async function runScript({ folder, code, cacheDir, hookLimit, say }) {
  // Node says where in the source an error was only for code that it loaded from a file.
  await mkdir(cacheDir, { recursive: true });
  const place = await mkdtemp(join(cacheDir, 'script-'));
  const file = join(place, 'script.mjs');
  await writeFile(file, code);
  const removeFile = () => rm(place, { recursive: true, force: true });

  let worker, timer;
  let calls = new Map(); // by id, in the order they were made

  const tooSlow = what => `${what} did not answer within ${hookLimit} ms.`;
  const answerAll = message => {
    const unanswered = calls;
    calls = new Map();
    for (const { hook, resolve } of unanswered.values()) resolve({ error: { hook, message } });
  };
  const end = async () => {
    clearTimeout(timer);
    const ending = worker;
    worker = undefined;
    await ending?.terminate();
  };

  const start = () => new Promise((resolve, reject) => {
    const made = new Worker(workerFile, {
      workerData: { folder, file }, execArgv: ['--enable-source-maps'], stdout: true, stderr: true,
    });
    worker = made;
    const fail = message => end().then(() => reject(new Error(message)));
    timer = setTimeout(() => fail(tooSlow('The script')), hookLimit);
    for (const stream of [made.stdout, made.stderr])
      stream.setEncoding('utf8').on('data', text => say({ log: text.replace(/\n$/, '') }));
    made.on('error', error => (worker === made ? fail(error.message).then(() => restart(undefined, error.message)) : undefined));
    made.on('message', message => {
      if (worker !== made) return; // from a thread that is being stopped
      if (message.call) return say(message);
      if (message.loaded) return clearTimeout(timer), resolve();
      if (message.failed) return fail(message.failed);
      if (message.began) return (timer = setTimeout(() => restart(message.began, tooSlow(`The hook "${calls.get(message.began).hook}"`)), hookLimit));
      clearTimeout(timer);
      const { id, ...answer } = message;
      calls.get(id).resolve(answer);
      calls.delete(id);
      return undefined;
    });
  });

  const restart = async (id, message) => {
    await end();
    const guilty = calls.get(id);
    calls.delete(id);
    guilty?.resolve({ error: { hook: guilty.hook, message } });
    answerAll(again);
    try {
      await start();
      say({ restarted: { message } });
    } catch (error) {
      say({ failed: { message: error.message } });
    }
  };

  await start().catch(async error => {
    await removeFile();
    throw error;
  });
  return {
    call: (id, hook, args) => new Promise(resolve => {
      if (!worker) return resolve({ error: { hook, message: stopped } });
      calls.set(id, { hook, resolve });
      return worker.postMessage({ id, hook, args });
    }),
    async end() {
      await end();
      await removeFile();
      answerAll(stopped);
    },
  };
}
