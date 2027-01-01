// The one Node program a studio host runs beside itself. It serves the studio's pages and runs its script.
//
// Its argument is JSON: { folder, script, cacheDir, hookLimit, isRender }. The host writes a line of JSON for each call of a hook,
// { id, hook, args }, and reads one for each answer, { id, result } or { id, error: { hook, message } }. Between them come
//   { ready: { pages, script } }  once, when pages are served; `script` says whether the script has loaded
//   { failed: { message } }     a script could not be loaded
//   { restarted: { message } }  a hook hung, and the script began anew
//   { error: { hook, message } } a request from a page failed
//   { call: { name, args } }    the script or a page asks something of the host
//   { log }                     the script printed something
// The host also writes { host } with what it holds and { problem } with a mistake or null, for every page to show.
// It ends when its input does. In a render no pages are served, and the script's random numbers are the same each time.
import { randomInt } from 'node:crypto';
import { createInterface } from 'node:readline';
import { bundleScript } from './script-bundle.mjs';
import { runScript } from './script-runner.mjs';
import { startStudioServer } from './studio-server.mjs';

const { folder, script, cacheDir, hookLimit, isRender } = JSON.parse(process.argv[2]);
const write = message => process.stdout.write(`${JSON.stringify(message)}\n`);

const renderSeed = 1;
const noPages = { pages: '', show() {}, async close() {} };
let pageRequests = 0;
// What a script asks goes to the host, all but what it publishes, which only pages are shown.
function say(message) {
  if (message.call?.name === 'publish') serving.then(server => server.show({ script: message.call.args[0] }));
  else write(message);
}

const noScript = { call: async (id, hook) => ({ error: { hook, message: 'There is no script running.' } }), show() {}, async end() {} };
async function load() {
  try {
    const { code } = await bundleScript(folder, script);
    return await runScript({ folder, code, cacheDir, hookLimit, say, seed: isRender ? renderSeed : randomInt(2 ** 32) });
  } catch (error) {
    say({ failed: { message: error.message } });
    return noScript;
  }
}

const loading = load();
// What is given to the script goes to it in the order it came in.
const answer = (id, hook, args) => loading.then(running => running.call(id, hook, args));
const serving = isRender ? Promise.resolve(noPages) : startStudioServer({
  folder,
  cacheDir,
  async request(name, value) {
    const answered = await answer(`page ${(pageRequests += 1)}`, 'request', [name, value ?? null]);
    if (answered.error) write({ error: answered.error }); // the page that asked is not the only one to know
    return answered;
  },
  ask: (name, args) => write({ call: { name, args } }),
});
// The thread that runs the script does one call at a time and in order, so none is waited for here.
const lines = createInterface({ input: process.stdin });
lines.on('line', async line => {
  const { id, hook, args, ...shown } = JSON.parse(line);
  if (hook) return write({ id, ...(await answer(id, hook, args)) });
  if (shown.host) loading.then(running => running.show(shown.host));
  return (await serving).show(shown);
});
lines.on('close', async () => {
  await (await loading).end();
  await (await serving).close();
});
const [{ pages }, running] = await Promise.all([serving, loading]);
say({ ready: { pages, script: running !== noScript } });
