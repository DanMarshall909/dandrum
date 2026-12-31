// A page's built files are checked in, so they can be left behind by a change to the page's sources. The build
// records what it was made from, and the check names a page whose sources have changed since.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { ALWAYS_SOURCES, HASH_FILE, OUT_FOLDER, recordOf, sourceHashPlugin, staleness } from '../../scripts/page-source-hash.mjs';

const tool = fileURLToPath(new URL('../../scripts/page-source-hash.mjs', import.meta.url));
const folders = [];
after(() => { for (const folder of folders) rmSync(folder, { recursive: true, force: true }); });

/** A repository holding one page, built from `src/main.js`, a file beside the page and the files every page has. */
function newPage() {
  const root = mkdtempSync(path.join(tmpdir(), 'dandrum page '));
  folders.push(root);
  const page = path.join(root, 'products/bright-keys/screen');
  mkdirSync(path.join(page, 'src'), { recursive: true });
  mkdirSync(path.join(root, 'products/bright-keys/generated'), { recursive: true });
  writeFileSync(path.join(page, 'src/main.js'), 'import "../../generated/bindings.mjs";\n');
  writeFileSync(path.join(root, 'products/bright-keys/generated/bindings.mjs'), 'export const calls = [];\n');
  writeFileSync(path.join(page, 'index.html'), '<!doctype html>\n');
  writeFileSync(path.join(page, 'package.json'), '{}\n');
  writeFileSync(path.join(page, 'package-lock.json'), '{}\n');
  writeFileSync(path.join(page, 'vite.config.mjs'), 'export default {};\n');
  mkdirSync(path.join(root, 'scripts'), { recursive: true });
  writeFileSync(path.join(root, 'scripts/banner.mjs'), 'export const banner = 1;\n');
  return { root, page, name: 'products/bright-keys/screen' };
}

/** Builds as the plugin does within Vite: it is told the page's folder and asks which modules were bundled. */
function build({ page }, modules = ['src/main.js', '../generated/bindings.mjs']) {
  const plugin = sourceHashPlugin();
  plugin.configResolved({ root: page, configFileDependencies: [path.join(page, 'vite.config.mjs'), path.join(page, '../../../scripts/banner.mjs')] });
  const emitted = [];
  const ids = [...modules.map(file => `${path.join(page, file)}?v=1`), '\0virtual:helper', path.join(page, 'node_modules/react/index.js')];
  plugin.generateBundle.call({ getModuleIds: () => ids, emitFile: file => emitted.push(file) });
  assert.deepEqual(emitted.map(file => [file.type, file.fileName]), [['asset', HASH_FILE]]);
  mkdirSync(path.join(page, OUT_FOLDER), { recursive: true });
  writeFileSync(path.join(page, OUT_FOLDER, HASH_FILE), emitted[0].source);
  return JSON.parse(emitted[0].source);
}

const check = ({ root }, ...pages) => spawnSync(process.execPath, [tool, '--check', ...pages], { cwd: root, encoding: 'utf8' });

test('a build records the page\'s own sources, by path from the page, and not the packages it installs', () => {
  const page = newPage();
  const record = build(page);
  assert.deepEqual(Object.keys(record.sources), ['../../../scripts/banner.mjs', '../generated/bindings.mjs', 'index.html', 'package-lock.json', 'package.json', 'src/main.js', 'vite.config.mjs']);
  assert.match(record.hash, /^[0-9a-f]{64}$/);
  // sha256sum of the text written for src/main.js above
  assert.equal(record.sources['src/main.js'], '68397045d730773ff2a0de904650b44993ea4dd3bb0b3a52f7246f90caccf52b');
  assert.deepEqual(record, recordOf(page.page, Object.keys(record.sources)), 'the same sources give the same record');
  for (const file of ['index.html', 'package.json', 'package-lock.json', 'vite.config.mjs', 'tsconfig.json'])
    assert.ok(ALWAYS_SOURCES.includes(file), `${file} is a source of every page that has it`);
});

test('a page built from the sources present passes', () => {
  const page = newPage();
  build(page);
  assert.equal(staleness(page.page), null);
  const run = check(page, page.name);
  assert.equal(run.status, 0, run.stderr);
  assert.match(run.stdout, /1 page: built files are current\./);
});

test('a source changed without a build is named with the page and the command that rebuilds it', () => {
  const cases = [
    ['src/main.js', 'src/main.js'],
    ['../generated/bindings.mjs', '../generated/bindings.mjs'],
    ['package-lock.json', 'package-lock.json'],
    ['vite.config.mjs', 'vite.config.mjs'],
    ['../../../scripts/banner.mjs', '../../../scripts/banner.mjs'], // what the build configuration imports
  ];
  for (const [file, named] of cases) {
    const page = newPage();
    build(page);
    writeFileSync(path.join(page.page, file), `${readFileSync(path.join(page.page, file), 'utf8')}// changed\n`);
    const run = check(page, page.name);
    assert.equal(run.status, 1, file);
    assert.equal(run.stderr.trim(), `${page.name}: its built files are stale: ${named} has changed since they were built. `
      + `Run: npm ci --prefix ${page.name} && npm run build --prefix ${page.name}`);
  }
});

test('a source removed, a source added and a missing record are each named', () => {
  let page = newPage();
  build(page);
  rmSync(path.join(page.page, 'src/main.js'));
  assert.match(check(page, page.name).stderr, /its built files are stale: src\/main\.js is missing\. Run: npm ci/);

  page = newPage();
  build(page);
  writeFileSync(path.join(page.page, 'tsconfig.json'), '{}\n');
  assert.match(check(page, page.name).stderr, /its built files are stale: tsconfig\.json was added since they were built\. Run: npm ci/);

  page = newPage();
  const run = check(page, page.name);
  assert.equal(run.status, 1);
  assert.match(run.stderr, new RegExp(`${page.name}: its built files have no ${OUT_FOLDER}/${HASH_FILE}, so they cannot be checked\\. Run: npm ci`));

  page = newPage();
  build(page);
  writeFileSync(path.join(page.page, OUT_FOLDER, HASH_FILE), '{ not json');
  assert.match(check(page, page.name).stderr, /its built files have a record that cannot be read\. Run: npm ci/);

  page = newPage();
  const record = build(page);
  writeFileSync(path.join(page.page, OUT_FOLDER, HASH_FILE), JSON.stringify({ ...record, hash: '0'.repeat(64) }));
  assert.match(check(page, page.name).stderr, /its built files have a record that was changed by hand\. Run: npm ci/);
});

test('every stale page is named in one run, and a current one beside it is not', () => {
  const page = newPage();
  build(page);
  const second = path.join(page.root, 'web/pads');
  mkdirSync(path.join(second, 'src'), { recursive: true });
  writeFileSync(path.join(second, 'src/main.js'), '');
  writeFileSync(path.join(second, 'index.html'), '');
  build({ page: second }, ['src/main.js']);
  writeFileSync(path.join(second, 'src/main.js'), 'changed');
  const third = path.join(page.root, 'web/keys');
  mkdirSync(third, { recursive: true });
  const run = check(page, page.name, 'web/pads', 'web/keys');
  assert.equal(run.status, 1);
  assert.deepEqual(run.stderr.trim().split('\n').map(line => line.split(':')[0]), ['web/pads', 'web/keys']);
  assert.equal(check(page).status, 2, 'a check of no page is a mistake, not a pass');
});
