// The guide that a new studio carries, and its examples, held against the studio API.
import assert from 'node:assert/strict';
import { cp, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { hookNames } from '../api/host.mjs';
import { typeErrors, writeEditorSettings } from '../server/editor-types.mjs';
import { bundleScript } from '../server/script-bundle.mjs';

const template = fileURLToPath(new URL('../../../scripts/scaffold-templates/studio', import.meta.url));
const bar = { from: 0, to: 4 };
/** One bar cut in uneven places, some of them on a step and some not. */
const cuts = [0, 0.1, 0.25, 0.37, 1, 1.0000001, 1.5, 2.75, 3.125, 3.99, 4];
const pieces = cuts.slice(1).map((to, index) => ({ from: cuts[index], to }));

async function takeExample(t) {
  const folder = await mkdtemp(join(tmpdir(), 'dandrum-example-'));
  t.after(() => rm(folder, { recursive: true, force: true }));
  await cp(join(template, '.agents/skills/studio-sequencer/example'), folder, { recursive: true });
  return folder;
}

/** What one file of the example exports. */
async function load(t, name) {
  const folder = await takeExample(t);
  const { code } = await bundleScript(folder, `script/${name}.ts`);
  const file = join(folder, 'bundled.mjs');
  await writeFile(file, code);
  return import(pathToFileURL(file).href);
}

const beatsOf = events => events.map(({ beat }) => beat);

test('a row of steps with steps 1 and 9 on', async t => {
  const { steps } = await load(t, 'steps');
  const { loop } = await load(t, 'loop');
  const row = steps('x.......X.......');
  assert.deepEqual(row, [{ beat: 0, velocity: 0.7 }, { beat: 2, velocity: 1 }]);
  assert.deepEqual(beatsOf(loop({ from: 0, to: 12 }, 4, row)), [0, 2, 4, 6, 8, 10]);
});

test('a loop of any length gives each event once, also one played ahead of the beat', async t => {
  const { loop } = await load(t, 'loop');
  const ahead = [{ beat: 0 }, { beat: 1.75 }, { beat: -0.05 }];
  assert.deepEqual(beatsOf(loop({ from: 0, to: 5.25 }, 1.75, ahead)).sort((a, b) => a - b).map(beat => +beat.toFixed(6)),
    [0, 1.7, 1.75, 1.75, 3.45, 3.5, 3.5, 5.2], 'nothing is before beat 0');
  assert.deepEqual(loop(bar, 4, []), []);
});

test('swing of 75 percent plays every second sixteenth half a sixteenth late', async t => {
  const { swing } = await load(t, 'swing');
  const row = Array.from({ length: 8 }, (_, step) => ({ beat: step / 4 }));
  assert.deepEqual(beatsOf(swing(row, 75)), [0, 0.375, 0.5, 0.875, 1, 1.375, 1.5, 1.875]);
  assert.deepEqual(beatsOf(swing(row, 50)), beatsOf(row));
});

test('a song order lays its sections end to end', async t => {
  const { songOrder } = await load(t, 'song-order');
  const song = songOrder([{ pattern: [{ beat: 0, note: 1 }], length: 4, times: 2 }, { pattern: [{ beat: 1, note: 2 }], length: 2, times: 1 }]);
  assert.deepEqual(song, { pattern: [{ beat: 0, note: 1 }, { beat: 4, note: 1 }, { beat: 9, note: 2 }], length: 10 });
});

test('lights follow the step, and the one before goes dark', async t => {
  const { controllers, lights } = await load(t, 'lights');
  assert.deepEqual(lights('Pads', controllers.fourByFour, 4).map(({ beat, bytes }) => [beat, ...bytes]), [
    [0, 0x80, 39, 0], [0, 0x90, 36, 127],
    [0.25, 0x80, 36, 0], [0.25, 0x90, 37, 127],
    [0.5, 0x80, 37, 0], [0.5, 0x90, 38, 127],
    [0.75, 0x80, 38, 0], [0.75, 0x90, 39, 127],
  ]);
});

test('sixteen steps read from left to right and from the upper row to the lower on each controller', async t => {
  const { controllers } = await load(t, 'lights');
  const corners = ({ note }) => [0, 7, 8, 15].map(note);
  assert.deepEqual(corners(controllers.launchpad), [81, 88, 71, 78]);
  assert.deepEqual(corners(controllers.apcMini), [8, 15, 0, 7]);
  assert.deepEqual(corners(controllers.apcMiniMk2), [8, 15, 0, 7]);
});

test('every example gives the same events however the time is divided', async t => {
  const [{ loop }, { steps }, { swing }, { songOrder }, { controllers, lights }] =
    await Promise.all(['loop', 'steps', 'swing', 'song-order', 'lights'].map(name => load(t, name)));
  const row = steps('x.xXx..xxx.x.xxx');
  const song = songOrder([{ pattern: swing(row, 62), length: 1.5, times: 2 }, { pattern: row, length: 1, times: 1 }]);
  const examples = {
    steps: span => loop(span, 4, row),
    'a short loop': span => loop(span, 0.7, row),
    swing: span => loop(span, 4, swing(row, 67)),
    'song order': span => loop(span, song.length, song.pattern),
    lights: span => loop(span, 4, lights('Pads', controllers.launchpad, 16)),
  };
  const inOrder = events => events.map(event => JSON.stringify(event)).sort();
  for (const [name, play] of Object.entries(examples)) {
    const whole = play(bar);
    assert.ok(whole.length > 4, name);
    assert.deepEqual(inOrder(pieces.flatMap(play)), inOrder(whole), name);
  }
});

test('the whole example has no mistake an editor would show, and one that no longer fits is named', { timeout: 60_000 }, async t => {
  const folder = await takeExample(t);
  await writeEditorSettings(folder);
  assert.deepEqual(await typeErrors(folder), []);
  for (const [file, used, renamed] of [['script/main.ts', 'retake', 'retakeFrom'], ['script/lights.ts', 'Message', 'MidiOut'], ['pages/main/main.tsx', 'useStudio', 'useHost']]) {
    const path = join(folder, file);
    const text = await readFile(path, 'utf8');
    await writeFile(path, text.replaceAll(used, renamed)); // as if the API had been changed and not the example
    const errors = await typeErrors(folder);
    assert.ok(errors.some(error => error.startsWith(`${file}:`) && error.includes(renamed)), `${file}: ${errors.join('\n')}`);
    await writeFile(path, text);
  }
});

test('the guide names every hook and every call, and no file that is not there', async () => {
  const guide = await readFile(join(template, 'AGENTS.md'), 'utf8');
  for (const hook of hookNames) assert.match(guide, new RegExp(`\`[^\`]*\\b${hook}\\b`), `the hook ${hook}`);
  for (const [file, name] of [['index.ts', 'the script'], ['page.ts', 'a page']]) {
    const api = await readFile(new URL(`../api/${file}`, import.meta.url), 'utf8');
    for (const [, call] of api.matchAll(/^export (?:const|function) (\w+)/gm)) assert.match(guide, new RegExp(`\`[^\`]*\\b${call}\\b`), `${call} of ${name}`);
  }
  const skill = await readFile(join(template, '.agents/skills/studio-sequencer/SKILL.md'), 'utf8');
  for (const [, file] of skill.matchAll(/^\| `([^`]+)`/gm)) await readFile(join(template, '.agents/skills/studio-sequencer/example', file)).catch(error => assert.equal(error.code, 'EISDIR', file));
  const dandrum = fileURLToPath(new URL('../../..', import.meta.url));
  for (const [, file] of guide.matchAll(/\$DANDRUM\/([\w./-]+)/g))
    if (!file.includes('node_modules')) await readFile(join(dandrum, file)).catch(error => assert.equal(error.code, 'EISDIR', file));
});
