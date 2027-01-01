// The studio process as the host runs it: a line of JSON for each call of a hook, and one for each answer.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { makeStudio, scriptFile } from './studio-folder.mjs';

const program = fileURLToPath(new URL('../server/studio-process.mjs', import.meta.url));
const hookLimit = 300;
const span = { from: 0, to: 1 };

async function open(t, script) {
  const studio = await makeStudio();
  await studio.save(scriptFile, script);
  const cacheDir = await mkdtemp(join(tmpdir(), 'dandrum-studio-cache-'));
  const settings = { folder: studio.folder, script: scriptFile, cacheDir, hookLimit };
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
  return { child, next, call };
}

const importing = `import { studio, play, retake, setLevel, setTempo, stop } from '@dandrum/studio';\n`;

test('a hook is called with what the host gives and its answer comes back', async t => {
  const { next, call } = await open(t, `${importing}
    let count = 0;
    export default studio({ span: ({ from, to }) => [{ track: 'bass', beat: from, note: count++, velocity: 1, length: to - from }] });`);
  const { ready } = await next(message => message.ready);
  assert.match(ready.pages, /^http:\/\/127\.0\.0\.1:\d+\/pages\/$/);
  assert.equal(ready.script, true);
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

test('the process ends with its host', async t => {
  const { child, next } = await open(t, `${importing} export default studio({});`);
  await next(message => message.ready);
  child.stdin.end();
  const [code] = await once(child, 'exit');
  assert.equal(code, 0);
});
