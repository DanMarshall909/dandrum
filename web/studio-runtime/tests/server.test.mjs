// A studio's page and script are TypeScript files in a folder that has no package.json, no node_modules and no build.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm } from 'node:fs/promises';
import { get } from 'node:http';
import { networkInterfaces, tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { after, before, test } from 'node:test';
import { typeErrors, writeEditorSettings } from '../server/editor-types.mjs';
import { startStudioServer } from '../server/studio-server.mjs';
import { makeStudio, pageFile, pageName, pageSaying } from './studio-folder.mjs';

const patience = 20_000;
const noDisplay = 77;
let studio, server, cacheDir;

before(async () => {
  studio = await makeStudio();
  await writeEditorSettings(studio.folder);
  cacheDir = await mkdtemp(join(tmpdir(), 'dandrum-studio-cache-'));
  server = await startStudioServer({ folder: studio.folder, cacheDir });
});

after(async () => {
  await server?.close();
  await studio?.remove();
  if (cacheDir) await rm(cacheDir, { recursive: true, force: true });
});

test('a saved page is shown in its web view without a build', { timeout: patience * 2 }, async t => {
  const viewer = process.env.DANDRUM_STUDIO_PAGE_VIEWER;
  if (!viewer) return t.skip('DANDRUM_STUDIO_PAGE_VIEWER does not name the web view program');
  const start = await studio.files();
  const view = spawn(viewer, [server.pageUrl(pageName)], { stdio: ['pipe', 'pipe', 'inherit'] });
  // Closing its input lets it end its browser as well; a kill would leave that running with our end of its output.
  t.after(async () => {
    if (view.exitCode !== null) return;
    view.stdin.end();
    await once(view, 'exit');
  });
  const shown = createInterface({ input: view.stdout })[Symbol.asyncIterator]();
  const waitFor = async wanted => {
    for (;;) {
      const { value, done } = await shown.next();
      if (done) return false;
      if (value === wanted) return true;
    }
  };
  if (!(await waitFor('first on API 1'))) {
    const code = view.exitCode ?? (await once(view, 'exit'))[0];
    if (code === noDisplay) return t.skip('no display');
    assert.fail(`the web view ended with ${code} before it showed the page`);
  }
  const savedAt = performance.now();
  await studio.save(pageFile, pageSaying('second'));
  assert.ok(await waitFor('second on API 1'), 'the saved change is shown');
  const took = performance.now() - savedAt;
  assert.ok(took < 1000, `within a second of the save, not ${Math.round(took)} ms`);
  assert.deepEqual(await studio.files(), start, 'the folder holds only what it started with');
});

test('a page that is not there is refused, naming it', async () => {
  const answer = await fetch(server.pageUrl('mixer'));
  assert.equal(answer.status, 404);
  assert.match(await answer.text(), /pages\/mixer\/main\.tsx/);
});

test('a page is served to this computer alone', async t => {
  const { port } = new URL(server.pages);
  const elsewhere = Object.values(networkInterfaces()).flat().filter(({ internal, family }) => !internal && family === 'IPv4');
  for (const { address } of elsewhere)
    await assert.rejects(fetch(`http://${address}:${port}/pages/${pageName}/`), /fetch failed/, address);
  if (elsewhere.length === 0) t.diagnostic('this computer has no other address to try');

  const answer = await new Promise((resolve, reject) =>
    get(server.pageUrl(pageName), { headers: { Host: `studio.example:${port}` } }, resolve).on('error', reject));
  answer.resume();
  assert.equal(answer.statusCode, 403, 'a name elsewhere that leads here');
});

test('an editor sees the types of the API and of React', { timeout: patience * 2 }, async () => {
  assert.deepEqual(await typeErrors(studio.folder), []);
  await studio.save('script/wrong.ts', "import { studio } from '@dandrum/studio';\nexport default studio({ spam: () => [] });\n");
  const errors = (await typeErrors(studio.folder)).filter(error => error.includes('wrong.ts'));
  assert.equal(errors.length, 1);
  assert.match(errors[0], /'spam' does not exist/);
});
