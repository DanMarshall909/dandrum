// A value travels from the generated page client through the generated C++ dispatch to a hand-written Rust
// function and back, exactly. The host program stands where the web view stands; nothing else is replaced.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { after, test } from 'node:test';

import { fileURLToPath } from 'node:url';

import { DEFAULT_OUT, errorCodes, generate, generatedFiles } from '../../scripts/generate-screen-bindings.mjs';
import { createBindings } from '../screen-bindings/generated/bindings.mjs';
import { createSilentBackend } from '../screen-bindings/generated/silent-bindings.mjs';

const hostProgram = process.env.DANDRUM_SCREEN_BINDINGS_HOST;
assert.ok(hostProgram, 'DANDRUM_SCREEN_BINDINGS_HOST names the built dandrum-screen-bindings-host');

const host = spawn(hostProgram, { stdio: ['pipe', 'pipe', 'inherit'] });
const answers = createInterface({ input: host.stdout })[Symbol.asyncIterator]();
after(() => host.kill());

/** Sends one line as a web view would call a native function, and reads the answer. Calls are made one at a time. */
async function send(call, ...args) {
  host.stdin.write(`${JSON.stringify({ call, args })}\n`);
  const { value, done } = await answers.next();
  assert.equal(done, false, 'the host answered');
  return JSON.parse(value);
}

const backend = { getNativeFunction: name => (...args) => send(name, ...args), addEventListener: () => 0, removeEventListener: () => {} };
const bindings = createBindings(backend);
const codeOf = async promise => { try { await promise; } catch (error) { return error.code; } return 'no error'; };
const reached = async () => (await bindings.callsSoFar()).count;

test('each type travels from the page to Rust and back with exactly its value', async () => {
  const cases = [
    { flag: true, count: 2147483647, ratio: 0.1, label: 'sixteen bytes ok' },
    { flag: false, count: -2147483648, ratio: -123456.789, label: '' },
    { flag: true, count: 0, ratio: 1000000000, label: 'héllo wörld' },
    { flag: false, count: -1, ratio: -0.000001, label: '"quoted" \\ /' },
    { flag: true, count: 7, ratio: 3, label: '🎹🎛' },
  ];
  for (const values of cases) assert.deepEqual(await bindings.echo(values), values);
});

test('a number comes back to 15 significant digits, the precision a web view carries', async () => {
  const sent = { flag: true, count: 1, label: '' };
  assert.equal((await bindings.echo({ ...sent, ratio: 0.30000000000000004 })).ratio, 0.3);
  assert.equal((await bindings.echo({ ...sent, ratio: 123456.789012345 })).ratio, 123456.789012345);
});

test('an answer only Rust could have worked out comes back', async () => {
  assert.deepEqual(await bindings.shoutTwice({ word: 'straße', times: 21 }), { shout: 'STRASSESTRASSE', doubled: 42 });
  assert.deepEqual(await bindings.ping(), {});
});

test('a call the host refuses does not reach Rust, and the page is told why with the stand-in\'s own words', async () => {
  const silent = createSilentBackend();
  const before = await reached();
  const refused = [
    ['echo', { flag: true, count: 2147483648, ratio: 0, label: '' }, errorCodes.outOfRange],
    ['echo', { flag: 1, count: 0, ratio: 0, label: '' }, errorCodes.wrongType],
    ['echo', { flag: true, count: 0.5, ratio: 0, label: '' }, errorCodes.wrongType],
    ['echo', { flag: true, count: 0, ratio: '0', label: '' }, errorCodes.wrongType],
    ['echo', { flag: true, count: 0, ratio: 0, label: 7 }, errorCodes.wrongType],
    ['echo', { flag: true, count: 0, ratio: 0, label: 'seventeen bytes!!' }, errorCodes.tooLong],
    ['echo', { flag: true, count: 0, ratio: 0, label: 'ééééééééé' }, errorCodes.tooLong],
    ['echo', { flag: true, count: 0, ratio: 0 }, errorCodes.missingArgument],
    ['echo', { flag: true, count: 0, ratio: 0, label: '', extra: 1 }, errorCodes.unknownArgument],
    ['echo', [1, 2], errorCodes.notAnObject],
    ['echo', 'text', errorCodes.notAnObject],
    ['echo', null, errorCodes.notAnObject],
    // Several faults at once: the order of the checks decides the code, and is the same on both sides.
    ['shoutTwice', { times: 999, extra: 1 }, errorCodes.unknownArgument],
    ['shoutTwice', { times: 999 }, errorCodes.missingArgument],
    ['shoutTwice', { word: 'far too long a word', times: 999 }, errorCodes.tooLong],
    ['shoutTwice', { word: 7, times: 999 }, errorCodes.wrongType],
    ['ping', { extra: true }, errorCodes.unknownArgument],
    ['ping', { b: 1, a: 3 }, errorCodes.unknownArgument],
    ['ping', { ab: 1, a: 3 }, errorCodes.unknownArgument],
    ['ping', { a: 1, 2: 2 }, errorCodes.unknownArgument],
    ['ping', { '\u{1F3B9}': 1, '\uFFFD': 2 }, errorCodes.unknownArgument],
    ['notDeclared', {}, errorCodes.unknownCall],
    ['toString', {}, errorCodes.unknownCall],
  ];
  for (const [call, values, code] of refused) {
    const fromHost = await send(call, values);
    assert.equal(fromHost.ok, false, `${call} ${JSON.stringify(values)}`);
    assert.equal(fromHost.error.code, code, `${call} ${JSON.stringify(values)}`);
    assert.deepEqual(fromHost, await silent.getNativeFunction(call)(values), 'the stand-in refuses with the same code and message');
  }
  assert.equal((await send('ping', { b: 1, a: 3 })).error.message, "ping: 'a' is not declared");
  assert.equal((await send('ping', { '\u{1F3B9}': 1, '\uFFFD': 2 })).error.message, "ping: '\uFFFD' is not declared");
  assert.equal(await reached(), before, 'no refused call reached an implementation');
  await bindings.ping();
  assert.equal(await reached(), before + 1);
});

test('a call sent with no values is answered as one sent an empty object', async () => {
  assert.deepEqual(await send('ping'), { ok: true, result: {} });
  assert.equal((await send('echo')).error.code, errorCodes.missingArgument);
});

test('an implementation that breaks its declaration is reported, not passed on', async () => {
  for (const how of [0, 1, 2, 3]) {
    const answer = await send('misbehave', { how });
    assert.equal(answer.ok, false, `how ${how}`);
    assert.equal(answer.error.code, errorCodes.badResult, `how ${how}`);
    assert.equal(await codeOf(bindings.misbehave({ how })), errorCodes.badResult);
  }
  assert.match((await send('misbehave', { how: 0 })).error.message, /'level' must be from 0 to 1/);
  assert.match((await send('misbehave', { how: 1 })).error.message, /text longer than declared/);
  assert.match((await send('misbehave', { how: 2 })).error.message, /its implementation failed/);
  assert.match((await send('misbehave', { how: 3 })).error.message, /text longer than declared or holding a zero byte/);
  assert.deepEqual(await bindings.ping(), {}, 'the host goes on answering after an implementation panics');
});

test('a call added to the declaration does not build until its one Rust file exists', { timeout: 300000 }, context => {
  const cargo = process.env.DANDRUM_CARGO ?? path.join(homedir(), '.cargo/bin/cargo');
  if (!existsSync(cargo)) return context.skip(`no cargo at ${cargo}: the build of a call without its file was not checked`);
  const fixture = fileURLToPath(new URL('../screen-bindings/', import.meta.url));
  const copy = mkdtempSync(path.join(tmpdir(), 'dandrum bindings core '));
  context.after(() => rmSync(copy, { recursive: true, force: true }));
  for (const part of ['bindings.json', DEFAULT_OUT, 'core']) cpSync(path.join(fixture, part), path.join(copy, part), { recursive: true });
  const check = () => spawnSync(cargo, ['check', '--offline', '--manifest-path', path.join(copy, 'core/Cargo.toml')],
    { encoding: 'utf8', env: { ...process.env, CARGO_TARGET_DIR: path.join(copy, 'target') } });
  assert.equal(check().status, 0, 'the copy builds as it is');

  const file = path.join(copy, 'bindings.json');
  const declaration = JSON.parse(readFileSync(file, 'utf8'));
  declaration.calls.push({ name: 'halveLevel', params: { level: { type: 'number', min: 0, max: 1 } }, result: { level: { type: 'number', min: 0, max: 1 } } });
  writeFileSync(file, JSON.stringify(declaration));
  generate(file);
  const hand = path.join(copy, 'core/src');
  const before = readFileSync(path.join(hand, 'lib.rs'), 'utf8');
  const missing = check();
  assert.notEqual(missing.status, 0);
  assert.match(missing.stderr, /halve_level\.rs/, 'the build names the file that is missing');

  writeFileSync(path.join(hand, 'calls/halve_level.rs'),
    'use crate::bindings::{HalveLevelArgs, HalveLevelReply};\npub fn halve_level(args: HalveLevelArgs) -> HalveLevelReply { HalveLevelReply { level: args.level / 2.0 } }\n');
  const built = check();
  assert.equal(built.status, 0, built.stderr);
  assert.equal(readFileSync(path.join(hand, 'lib.rs'), 'utf8'), before, 'no other hand-written file changed');
  assert.ok(readFileSync(path.join(copy, DEFAULT_OUT, generatedFiles.abi), 'utf8').includes('dandrum_screen_call_halve_level'));
});

test('an implementation cannot keep the text it is lent beyond the call', { timeout: 300000 }, context => {
  const cargo = process.env.DANDRUM_CARGO ?? path.join(homedir(), '.cargo/bin/cargo');
  if (!existsSync(cargo)) return context.skip(`no cargo at ${cargo}: a kept text was not checked`);
  const fixture = fileURLToPath(new URL('../screen-bindings/', import.meta.url));
  const copy = mkdtempSync(path.join(tmpdir(), 'dandrum bindings core '));
  context.after(() => rmSync(copy, { recursive: true, force: true }));
  for (const part of [DEFAULT_OUT, 'core']) cpSync(path.join(fixture, part), path.join(copy, part), { recursive: true });
  // The host frees the text when the call returns, so an implementation asking to keep it for ever must not build.
  writeFileSync(path.join(copy, 'core/src/calls/echo.rs'), `use crate::bindings::{EchoArgs, EchoReply};
static KEPT: std::sync::Mutex<&'static str> = std::sync::Mutex::new("");
pub fn echo(args: EchoArgs<'static>) -> EchoReply {
    *KEPT.lock().unwrap() = args.label;
    EchoReply { flag: args.flag, count: args.count, ratio: args.ratio, label: String::new() }
}
`);
  const check = spawnSync(cargo, ['check', '--offline', '--manifest-path', path.join(copy, 'core/Cargo.toml')],
    { encoding: 'utf8', env: { ...process.env, CARGO_TARGET_DIR: path.join(copy, 'target') } });
  assert.notEqual(check.status, 0, 'keeping the text does not build');
  assert.match(check.stderr, /mismatched types|lifetime/);
});
