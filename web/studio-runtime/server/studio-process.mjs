// The one Node program a studio host runs beside itself. It serves the studio's pages and runs its script.
//
// Its argument is JSON: { folder, script, cacheDir, hookLimit }. The host writes a line of JSON for each call of a hook,
// { id, hook, args }, and reads one for each answer, { id, result } or { id, error: { hook, message } }. Between them come
//   { ready: { pages, script } }  once, when pages are served; `script` says whether the script has loaded
//   { failed: { message } }     a script could not be loaded
//   { restarted: { message } }  a hook hung, and the script began anew
//   { call: { name, args } }    the script asks something of the host
//   { log }                     the script printed something
// It ends when its input does.
import { createInterface } from 'node:readline';
import { bundleScript } from './script-bundle.mjs';
import { runScript } from './script-runner.mjs';
import { startStudioServer } from './studio-server.mjs';

const { folder, script, cacheDir, hookLimit } = JSON.parse(process.argv[2]);
const say = message => process.stdout.write(`${JSON.stringify(message)}\n`);

const noScript = { call: async (id, hook) => ({ error: { hook, message: 'There is no script running.' } }), async end() {} };
async function load() {
  try {
    const { code } = await bundleScript(folder, script);
    return await runScript({ folder, code, cacheDir, hookLimit, say });
  } catch (error) {
    say({ failed: { message: error.message } });
    return noScript;
  }
}

const loading = load();
const serving = startStudioServer({ folder, cacheDir });
// The thread that runs the script does one call at a time and in order, so none is waited for here.
const lines = createInterface({ input: process.stdin });
lines.on('line', async line => {
  const { id, hook, args } = JSON.parse(line);
  say({ id, ...(await (await loading).call(id, hook, args)) });
});
lines.on('close', async () => {
  await (await loading).end();
  await (await serving).close();
});
const [{ pages }, running] = await Promise.all([serving, loading]);
say({ ready: { pages, script: running !== noScript } });
