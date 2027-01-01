// The one Node program a studio host runs beside itself. It serves the studio's pages and runs its script.
//
// Its argument is JSON: { folder, script, song, cacheDir, hookLimit, isRender }. The host writes a line of JSON for each call of a hook,
// { id, hook, args }, and reads one for each answer, { id, result } or { id, error: { hook, message } }. Between them come
//   { ready: { pages, script } }  once, when pages are served; `script` says whether the script has loaded
//   { failed: { message } }     a script could not be loaded
//   { restarted: { message } }  a hook hung, and the script began anew
//   { error: { hook, message } } a request from a page failed
//   { call: { name, args } }    the script or a page asks something of the host
//   { log }                     the script printed something
// The host also writes { host } with what it holds and { problem } with a mistake or null, for every page to show.
// After a save it writes { changed: { files, script } }, and reads for each file that is the script's, a page's or data
//   { applied: { file, kind, mistake } }  with `mistake` if it is not applied and what was there goes on
// where `kind` is one of `script`, `page`, `data` and, for data that the script wrote itself, `own`. Then comes once
//   { settled: files }          those of the save that were not refused here
// It ends when its input does. In a render no pages are served, and the script's random numbers are the same each time.
import { randomInt } from 'node:crypto';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { writeEditorSettings } from './editor-types.mjs';
import { bundleScript } from './script-bundle.mjs';
import { runScript } from './script-runner.mjs';
import { isDataFile } from './studio-data.mjs';
import { startStudioServer } from './studio-server.mjs';

const settings = JSON.parse(process.argv[2]);
const { folder, script, cacheDir, hookLimit, isRender } = settings;
let { song } = settings; // the open one
const write = message => process.stdout.write(`${JSON.stringify(message)}\n`);

const renderSeed = 1;
const noPages = { pages: '', show() {}, mistakeIn: async () => undefined, async close() {} };
let hostState;
let pageRequests = 0;
let dataChanges = 0;
// What a script asks goes to the host, all but what it publishes, which only pages are shown.
function say(message) {
  if (message.call?.name === 'publish') serving.then(server => server.show({ script: message.call.args[0] }));
  else write(message);
}

const noScript = { call: async (id, hook) => ({ error: { hook, message: 'There is no script running.' } }), show() {}, async end() {} };
const isScriptFile = file => /\.(?:[cm]?[jt]sx?|json)$/.test(file);
const isPageFile = file => /\.(?:[cm]?[jt]sx?|css)$/.test(file);

let running = noScript;
let wasRefused = false; // what was saved last has a mistake
let bundled = { code: null, files: [] };
const start = ({ code }) => runScript({
  folder, code, cacheDir, hookLimit, say, seed: isRender ? renderSeed : randomInt(2 ** 32), hostState, song, isRender,
});
async function load() {
  try {
    const made = await bundleScript(folder, script);
    running = await start(made);
    bundled = made;
  } catch (error) {
    say({ failed: { message: error.message } });
  }
}

/** Puts the saved script in the place of the one that runs, which goes on if the saved one has a mistake. */
async function replaceScript(file) {
  try {
    const made = await bundleScript(folder, file);
    if (made.code !== bundled.code) {
      let known = song;
      const next = await start(made);
      // What has changed while it started was told to the old one alone.
      while (song !== known) {
        known = song;
        await next.call('opened meanwhile', 'song', [known]);
      }
      if (hostState) next.show(hostState);
      const old = running;
      running = next; // from here on every call is the new one's
      bundled = made;
      await old.end({ askAgain: true });
    }
    wasRefused = false;
    write({ applied: { file, kind: 'script' } });
  } catch (error) {
    wasRefused = true;
    write({ applied: { file, kind: 'script', mistake: error.message } });
  }
}

async function applyChanged({ files, script: file }) {
  const isOfScript = name => name === file || bundled.files.includes(name);
  // While the script has a mistake, what it is made of is not known.
  const ofScript = files.filter(name => isOfScript(name) || (running === noScript || wasRefused) && isScriptFile(name) && !name.startsWith('pages/'));
  if (ofScript.length > 0) await replaceScript(file);
  const refused = new Set(wasRefused ? ofScript : []);
  for (const name of files.filter(isDataFile)) {
    const { result, error } = await running.call(`data ${(dataChanges += 1)}`, 'data', [name]);
    if (running !== noScript) write({ applied: { file: name, kind: result?.isOwn ? 'own' : 'data', mistake: error?.message } });
    if (error && running !== noScript) refused.add(name);
  }
  for (const name of files) {
    if (!name.startsWith('pages/') || !isPageFile(name) || !existsSync(join(folder, name))) continue;
    const mistake = await (await serving).mistakeIn(name);
    write({ applied: { file: name, kind: 'page', mistake } });
    if (mistake) refused.add(name);
  }
  write({ settled: files.filter(name => !refused.has(name)) });
}

await writeEditorSettings(folder).catch(error => say({ log: `The editor's settings could not be written: ${error.message}` }));
const loading = load();
let applying = loading; // one save after another
// What is given to the script goes to it in the order it came in.
const answer = (id, hook, args) => loading.then(() => running.call(id, hook, args));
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
  if (hook === 'song') [song] = args;
  if (hook) return write({ id, ...(await answer(id, hook, args)) });
  if (shown.changed) return (applying = applying.then(() => applyChanged(shown.changed)));
  if (shown.host) {
    hostState = shown.host;
    loading.then(() => running.show(hostState));
  }
  return (await serving).show(shown);
});
lines.on('close', async () => {
  await applying;
  await running.end();
  await (await serving).close();
});
const [{ pages }] = await Promise.all([serving, loading]);
say({ ready: { pages, script: running !== noScript } });
