// The studio process as the host runs it: a line of JSON for each call of a hook, and one for each answer.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFileSync, writeFileSync } from 'node:fs';
import { mkdir, mkdtemp, readFile, readdir, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { dandrumPathFile, editorSettingsFile } from '../server/editor-types.mjs';
import { dandrumFolder } from '../server/runtime-paths.mjs';
import { replaceFile } from '../server/studio-data.mjs';
import { makeStudio, scriptFile } from './studio-folder.mjs';

const program = fileURLToPath(new URL('../server/studio-process.mjs', import.meta.url));
const hookLimit = 300;
const span = { from: 0, to: 1 };

async function open(t, script, given = {}) {
  const studio = await makeStudio();
  for (const [name, text] of Object.entries(given.files ?? {})) await studio.save(name, text);
  await studio.save(scriptFile, script);
  const cacheDir = await mkdtemp(join(tmpdir(), 'dandrum-studio-cache-'));
  const settings = { folder: studio.folder, script: scriptFile, song: 'first', cacheDir, hookLimit, isRender: given.isRender };
  const child = spawn(process.execPath, [program, JSON.stringify(settings)], { stdio: ['pipe', 'pipe', 'inherit'] });
  const waiting = [];
  const heard = [];
  createInterface({ input: child.stdout }).on('line', line => {
    heard.push(JSON.parse(line));
    for (const look of [...waiting]) look();
  });
  t.after(async () => {
    child.stdin.end();
    if (child.exitCode === null) await once(child, 'exit');
    await studio.remove();
    await rm(cacheDir, { recursive: true, force: true });
  });
  /** The first message that `is` holds for, now or later. It is given once. */
  const next = is => new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`not heard; heard ${JSON.stringify(heard)}`)), 10_000);
    const look = () => {
      const at = heard.findIndex(is);
      if (at < 0) return;
      clearTimeout(timer);
      waiting.splice(waiting.indexOf(look), 1);
      resolve(heard.splice(at, 1)[0]);
    };
    waiting.push(look);
    look();
  });
  let id = 0;
  const call = (hook, ...args) => {
    id += 1;
    const wanted = id;
    child.stdin.write(`${JSON.stringify({ id, hook, args })}\n`);
    return next(message => message.id === wanted);
  };
  const saved = (...files) => child.stdin.write(`${JSON.stringify({ changed: { files, script: scriptFile } })}\n`);
  return { child, next, call, saved, studio };
}

const importing = `import { studio, play, retake, setLevel, setTempo, stop } from '@dandrum/studio';\n`;

test('a hook is called with what the host gives and its answer comes back', async t => {
  const { next, call, studio } = await open(t, `${importing}
    let count = 0;
    export default studio({ span: ({ from, to }) => [{ track: 'bass', beat: from, note: count++, velocity: 1, length: to - from }] });`);
  const { ready } = await next(message => message.ready);
  assert.match(ready.pages, /^http:\/\/127\.0\.0\.1:\d+\/pages\/$/);
  assert.equal(ready.script, true);
  for (const file of [editorSettingsFile, dandrumPathFile])
    assert.ok((await readFile(join(studio.folder, file), 'utf8')).includes(dandrumFolder), `${file} says where Dandrum is`);
  assert.deepEqual((await call('span', { from: 2, to: 2.5 })).result, [{ track: 'bass', beat: 2, note: 0, velocity: 1, length: 0.5 }]);
  assert.equal((await call('span', span)).result[0].note, 1, 'the script keeps what it knows between calls');
});

test('a hook may take time over its answer', async t => {
  const { call } = await open(t, `${importing}
    export default studio({ span: async () => { await new Promise(resolve => setTimeout(resolve, 50)); return []; } });`);
  assert.deepEqual((await call('span', span)).result, []);
});

test('a hook that is left out does nothing', async t => {
  const { call } = await open(t, `${importing} export default studio({});`);
  assert.deepEqual(await call('midi', { input: 'Keys', bytes: [144, 60, 100] }), { id: 1 });
  assert.deepEqual(await call('start'), { id: 2 });
});

test('a hook that fails says which and where, and the others go on', async t => {
  const { call } = await open(t, `${importing}
    export default studio({
      midi: () => { throw new Error('no such pad'); },
      span: () => [],
    });`);
  const { error } = await call('midi', {});
  assert.equal(error.hook, 'midi');
  assert.match(error.message, /no such pad/);
  assert.match(error.message, /script\/main\.ts:4:/, 'as a line of the source and not of what runs');
  assert.deepEqual((await call('span', span)).result, []);
});

test('a request is answered by the function of its name', async t => {
  const { call } = await open(t, `${importing}
    export default studio({ requests: { toggle: step => ({ step, on: true }), clear: () => undefined } });`);
  assert.deepEqual((await call('request', 'toggle', 3)).result, { step: 3, on: true });
  const { error } = await call('request', 'toggel', 3);
  assert.match(error.message, /"toggel"/);
  assert.match(error.message, /toggle, clear/);
  assert.match((await call('request', 'constructor', 3)).error.message, /toggle, clear/);
});

test('what the script asks of the host is passed on in order', async t => {
  const { next, call } = await open(t, `${importing}
    export default studio({ start: () => { setTempo(90); setLevel('bass', 0.5); retake(4); retake(8, 'bass'); play(); stop(); } });`);
  await call('start');
  const calls = [];
  while (calls.length < 6) calls.push((await next(message => message.call)).call);
  assert.deepEqual(calls, [
    { name: 'setTempo', args: [90] },
    { name: 'setLevel', args: ['bass', 0.5] },
    { name: 'retake', args: [4, null] },
    { name: 'retake', args: [8, 'bass'] },
    { name: 'play', args: [] },
    { name: 'stop', args: [] },
  ]);
});

test('what the script prints is logged and not taken for an answer', async t => {
  const { next, call } = await open(t, `${importing}
    export default studio({ span: () => { console.log('{"id":1,"result":"no"}'); return []; } });`);
  assert.deepEqual((await call('span', span)).result, []);
  assert.equal((await next(message => message.log)).log, '{"id":1,"result":"no"}');
});

test('a hook that never returns is stopped and the script starts again', { timeout: 20_000 }, async t => {
  const { next, call } = await open(t, `${importing}
    let count = 0;
    export default studio({ span: () => [count++], midi: () => { for (;;) {} } });`);
  assert.deepEqual((await call('span', span)).result, [0]);
  const asked = performance.now();
  const { error } = await call('midi', {});
  const took = performance.now() - asked;
  assert.ok(took >= hookLimit && took < hookLimit + 1000, `${took} ms`);
  assert.equal(error.hook, 'midi');
  assert.match(error.message, /300 ms/);
  await next(message => message.restarted);
  assert.deepEqual((await call('span', span)).result, [0], 'from its file, as it began');
});

test('calls that waited behind a hook that hangs are answered as failed', { timeout: 20_000 }, async t => {
  const { call } = await open(t, `${importing}
    export default studio({ span: () => [], midi: () => { for (;;) {} } });`);
  const [hung, behind] = await Promise.all([call('midi', {}), call('span', span)]);
  assert.match(hung.error.message, /300 ms/);
  assert.match(behind.error.message, /started again/);
  assert.deepEqual([hung.error.askAgain, behind.error.askAgain], [undefined, true]);
});

test('a call made while the script starts again is not lost', { timeout: 20_000 }, async t => {
  const { next, call } = await open(t, `${importing}
    export default studio({ span: ({ from }) => [from], midi: () => { for (;;) {} } });`);
  await next(message => message.ready);
  let hung = false;
  const hanging = call('midi', {}).then(() => { hung = true; });
  const answers = [];
  for (let from = 0; !hung || answers.length < 3; from++) {
    const answer = await call('span', { from, to: from + 1 });
    if (!answer.error) answers.push([from, answer.result]);
    else assert.equal(answer.error.askAgain, true, answer.error.message);
  }
  await hanging;
  for (const [from, result] of answers) assert.deepEqual(result, [from]);
});

for (const [how, act] of [['ends itself', 'process.exit(3)'], ['fails outside a hook', "throw new Error('lost the beat')"]])
  test(`a script that ${how} is started again`, { timeout: 20_000 }, async t => {
    const { next, call } = await open(t, `${importing}
      let count = 0;
      export default studio({ span: () => [count++], midi: () => { setTimeout(() => { ${act}; }, 1); } });`);
    assert.deepEqual((await call('span', span)).result, [0]);
    await call('midi', {});
    assert.match((await next(message => message.restarted)).restarted.message, /lost the beat|ended itself/);
    assert.deepEqual((await call('span', span)).result, [0]);
  });

test('a script that fails every time it starts is given up', { timeout: 20_000 }, async t => {
  const { next, call } = await open(t, `${importing}
    setTimeout(() => { throw new Error('lost the beat'); }, 20);
    export default studio({ span: () => [] });`);
  assert.match((await next(message => message.failed)).failed.message, /lost the beat/);
  assert.match((await call('span', span)).error.message, /no script/i);
});

for (const [what, script, pattern] of [
  ['is not TypeScript', 'export default studio({', /script\/main\.ts:1:\d+: /],
  ['fails as it loads', `${importing} throw new Error('no patterns');`, /no patterns/],
  ['never finishes loading', 'for (;;) {}', /300 ms/],
  ['exports no hooks', 'export const a = 1;', /export default studio\(/],
  ['misspells a hook', `${importing} export default studio({ spam: () => [] } as any);`, /"spam".*span/],
  ['imports what there is not', `import x from 'left-pad'; export default x;`, /left-pad/],
])
  test(`a script that ${what} is refused, and the process goes on`, async t => {
    const { next, call, child } = await open(t, script);
    assert.match((await next(message => message.failed)).failed.message, pattern);
    assert.equal((await next(message => message.ready)).ready.script, false);
    assert.match((await call('span', span)).error.message, /no script/i);
    assert.equal(child.exitCode, null);
  });

const withData = `import { studio, readData, writeData } from '@dandrum/studio';
  let steps = readData('steps') ?? [];
  const told = [];
  export default studio({
    span: () => steps,
    song: name => { steps = readData('steps') ?? [name]; },
    data: (name, data) => { told.push([name, data ?? null]); if (name === 'steps') steps = data; },
    requests: { told: () => told, read: name => readData(name) ?? null, write: ([name, data]) => writeData(name, data), hang: () => { for (;;) {} } },
  });`;

test('data is a file of the open song or of the instrument', async t => {
  const { call, studio } = await open(t, withData, { files: { 'songs/first/steps.yaml': '[0, 2]\n' } });
  assert.deepEqual((await call('span', span)).result, [0, 2], 'it is read as the script loads');
  await call('request', 'write', ['steps', [0, 1.5]]);
  await call('request', 'write', ['data/settings', { swing: 0.6, rows: [{ name: 'kick', on: [0, 4] }] }]);
  assert.equal(await readFile(join(studio.folder, 'songs/first/steps.yaml'), 'utf8'), '[0, 1.5]\n');
  assert.equal(await readFile(join(studio.folder, 'data/settings.yaml'), 'utf8'), 'swing: 0.6\nrows:\n  - name: kick\n    on: [0, 4]\n');
  assert.deepEqual((await call('request', 'read', 'data/settings')).result, { swing: 0.6, rows: [{ name: 'kick', on: [0, 4] }] });
  assert.equal((await call('request', 'read', 'chords')).result, undefined, 'there is none');
  assert.ok(!(await studio.files()).some(file => file.endsWith('.part')));
});

test('another song has its own data, also once the script is started again', { timeout: 20_000 }, async t => {
  const { call, saved, studio, next } = await open(t, withData, { files: { 'songs/second/steps.yaml': '[7]' } });
  await call('song', 'second');
  assert.deepEqual((await call('span', span)).result, [7]);
  await call('request', 'hang');
  assert.deepEqual((await call('span', span)).result, [7], 'as it was started again');
  await studio.save(scriptFile, `${withData}\nconsole.log('new');`);
  saved(scriptFile);
  assert.deepEqual((await next(message => message.applied)).applied, { file: scriptFile, kind: 'script' });
  assert.deepEqual((await call('span', span)).result, [7], 'as it was replaced');
  await call('song', 'third');
  assert.deepEqual((await call('span', span)).result, ['third'], 'a song with no data yet');
});

test('a script that takes the place of another knows what the host told while it started', { timeout: 20_000 }, async t => {
  const script = `import { studio, host } from '@dandrum/studio';\n export default studio({ span: () => [host().tempo] });`;
  const { child, call, next, saved, studio } = await open(t, script);
  const tell = tempo => child.stdin.write(`${JSON.stringify({ host: { tempo } })}\n`);
  tell(100);
  assert.deepEqual((await call('span', span)).result, [100]);
  await studio.save(scriptFile, `${script}\n for (const end = Date.now() + 250; Date.now() < end;) {}`);
  saved(scriptFile);
  await new Promise(resolve => setTimeout(resolve, 120)); // it is starting now
  tell(140);
  await next(message => message.applied);
  assert.deepEqual((await call('span', span)).result, [140]);
});

test('data saved by something else is given to the script, and its own is not', async t => {
  const { call, saved, studio, next } = await open(t, withData);
  const steps = 'songs/first/steps.yaml';
  const save = async (file, text) => {
    await studio.save(file, text);
    saved(file);
    return (await next(message => message.applied)).applied;
  };
  await call('request', 'write', ['steps', [3]]);
  saved(steps);
  assert.deepEqual((await next(message => message.applied)).applied, { file: steps, kind: 'own' });
  assert.deepEqual(await save(steps, '[4, 5]'), { file: steps, kind: 'data' });
  assert.deepEqual((await call('span', span)).result, [4, 5]);
  assert.equal((await save(steps, '[3]\n')).kind, 'data', 'what the script once wrote, when something else has written since');
  assert.equal((await save('data/settings.yaml', 'swing: 0.5')).kind, 'data');
  assert.equal((await save('songs/second/steps.yaml', '[9]')).kind, 'own', 'a song that is not open is of no concern');
  assert.match((await save(steps, 'a: [1, 2')).mistake, /^songs\/first\/steps\.yaml:1:\d+: /);
  await rm(join(studio.folder, steps));
  saved(steps);
  await next(message => message.applied);
  assert.deepEqual((await call('request', 'told')).result, [['steps', [4, 5]], ['steps', [3]], ['data/settings', { swing: 0.5 }], ['steps', null]]);
});

test('once all of a save is judged, the files that were not refused are named', async t => {
  const { saved, studio, next } = await open(t, `import { one } from './one.ts';\n${withData}\nconsole.log(one);`, { files: { 'script/one.ts': 'export const one = 1;' } });
  const save = async files => {
    for (const [file, text] of Object.entries(files)) await studio.save(file, text);
    saved(...Object.keys(files));
    return (await next(message => message.settled)).settled;
  };
  assert.deepEqual(await save({ 'script/one.ts': 'export const one = 2;', 'notes.txt': 'mine' }), ['script/one.ts', 'notes.txt']);
  assert.deepEqual(await save({ 'script/one.ts': 'export const one = ;', 'notes.txt': 'ours' }), ['notes.txt'], 'a part of the script with a mistake');
  assert.deepEqual(await save({ 'notes.txt': 'theirs' }), ['notes.txt'], 'whatever was refused before');
  assert.deepEqual(await save({ 'script/one.ts': 'export const one = 3;' }), ['script/one.ts']);
  assert.deepEqual(await save({ 'songs/first/steps.yaml': 'a: [1, 2' }), []);
});

test('data outside the studio is refused and not touched', async t => {
  const { call, studio } = await open(t, withData);
  const outside = `${studio.folder}-outside`;
  await mkdir(outside);
  t.after(() => rm(outside, { recursive: true, force: true }));
  await writeFile(join(outside, 'steps.yaml'), 'mine');
  await studio.save('songs/first/mine.yaml', '[1]');
  await symlink(outside, join(studio.folder, 'songs/first/link'));
  for (const name of [`../../../${basename(outside)}/steps`, `data/../../${basename(outside)}/steps`, 'link/steps', '../second/steps', 'data/../script/main'])
    for (const [request, value] of [['read', name], ['write', [name, 1]]]) {
      const { error } = await call('request', request, value);
      assert.match(error?.message ?? 'not refused', /would be \/.*\.yaml, which is not in the studio's/, name);
      assert.ok(error.message.includes(name));
    }
  assert.equal(await readFile(join(outside, 'steps.yaml'), 'utf8'), 'mine');
  assert.deepEqual(await readdir(outside), ['steps.yaml']);
});

test('a render writes no data, and its script still reads what it wrote', async t => {
  const { call, studio, next } = await open(t, withData, { isRender: true, files: { 'songs/first/steps.yaml': '[1]' } });
  await next(message => message.ready);
  const before = await studio.files();
  await call('request', 'write', ['steps', [2]]);
  await call('request', 'write', ['data/new', 5]);
  assert.deepEqual((await call('request', 'read', 'steps')).result, [2]);
  assert.deepEqual((await call('request', 'read', 'data/new')).result, 5);
  assert.deepEqual(await studio.files(), before);
  assert.equal(await readFile(join(studio.folder, 'songs/first/steps.yaml'), 'utf8'), '[1]');
});

test('a write that is cut off leaves the file as it was', async t => {
  const studio = await makeStudio();
  t.after(studio.remove);
  await studio.save('data/settings.yaml', 'swing: 0.5\n');
  const file = join(studio.folder, 'data/settings.yaml');
  const before = await studio.files();
  const cutOff = (part, text) => {
    writeFileSync(part, text.slice(0, 4));
    assert.equal(readFileSync(file, 'utf8'), 'swing: 0.5\n', 'while it is written');
    throw new Error('no space');
  };
  assert.throws(() => replaceFile(file, 'swing: 0.75\n', cutOff), /no space/);
  assert.equal(readFileSync(file, 'utf8'), 'swing: 0.5\n');
  assert.deepEqual(await studio.files(), before);
});

test('the process ends with its host', async t => {
  const { child, next } = await open(t, `${importing} export default studio({});`);
  await next(message => message.ready);
  child.stdin.end();
  const [code] = await once(child, 'exit');
  assert.equal(code, 0);
});
