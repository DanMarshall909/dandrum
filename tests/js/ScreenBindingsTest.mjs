// The screen-bindings generator refuses a declaration it cannot generate safely, and the page client and
// silent stand-in it writes agree on every call, event and refusal.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { COMMAND, DEFAULT_OUT, EVENT_QUEUE_CAPACITY, HOST_IMPLEMENTED_FILE, errorCodes, generatedFiles, generate, starters, validate, GENERATED_NOTICE } from '../../scripts/generate-screen-bindings.mjs';

const generator = fileURLToPath(new URL('../../scripts/generate-screen-bindings.mjs', import.meta.url));
const unit = { type: 'number', min: 0, max: 1 };
const declaration = () => ({
  schemaVersion: 1,
  calls: [
    { name: 'setSwing', params: { amount: unit }, result: { amount: unit } },
    { name: 'renamePattern', params: { slot: { type: 'integer', min: 0, max: 15 }, name: { type: 'text', maxLength: 8 }, pinned: { type: 'boolean' } },
      result: { name: { type: 'text', maxLength: 8 } } },
    { name: 'clear', params: {}, result: {} },
  ],
  events: [{ name: 'swingChanged', payload: { amount: unit } }],
});
const builtIn = { schemaVersion: 1, calls: [{ name: 'noteOn', params: { note: { type: 'integer', min: 0, max: 127 } }, result: {} }], events: [] };

function refusal(change, options) {
  const changed = declaration();
  change(changed);
  try { validate(changed, options); } catch (error) { return error.message; }
  return 'accepted';
}

const scratch = mkdtempSync(path.join(tmpdir(), 'dandrum bindings '));
after(() => rmSync(scratch, { recursive: true, force: true }));
let folders = 0;
const newFolder = () => {
  const folder = path.join(scratch, `case ${++folders}`);
  mkdirSync(folder);
  return folder;
};

async function generated(source = declaration()) {
  const folder = newFolder();
  const file = path.join(folder, 'bindings.json');
  writeFileSync(file, JSON.stringify(source));
  generate(file, {});
  const load = name => import(pathToFileURL(path.join(folder, DEFAULT_OUT, name)).href);
  return { folder, file, client: await load(generatedFiles.client), silent: await load(generatedFiles.silent) };
}

async function codeOf(promise) {
  try { await promise; } catch (error) { return error.code; }
  return 'no error';
}

test('a declaration that is not valid names the entry and the rule', () => {
  const cases = [
    [d => d.calls.push({ name: 'setSwing', params: {}, result: {} }), "call 'setSwing' is declared twice"],
    [d => d.events.push({ name: 'setSwing', payload: {} }), "event 'setSwing' has the name of a call"],
    [d => { d.calls[0].params.amount = { type: 'decimal', min: 0, max: 1 }; }, "call 'setSwing', parameter 'amount': type 'decimal' is not one of boolean, integer, number, text"],
    [d => { d.calls[0].params.amount = { type: 'number', min: 0 }; }, "call 'setSwing', parameter 'amount': a number needs min and max"],
    [d => { d.calls[1].params.name = { type: 'text' }; }, "call 'renamePattern', parameter 'name': text needs maxLength"],
    [d => { d.calls[1].params.slot = { type: 'integer', min: 0.5, max: 3 }; }, "call 'renamePattern', parameter 'slot': an integer needs whole-number min and max within 32 bits"],
    [d => { d.calls[0].params.amount = { type: 'number', min: 2, max: 1 }; }, "call 'setSwing', parameter 'amount': min is above max"],
    [d => { d.calls[0].name = 'class'; }, "call 'class' is a reserved word in JavaScript, C++ or Rust"],
    [d => { d.calls[0].params = { fn: unit }; }, "call 'setSwing', parameter 'fn' is a reserved word in JavaScript, C++ or Rust"],
    [d => { d.calls[0].name = 'Set-Swing'; }, "call 'Set-Swing': a name is letters and digits starting with a lower-case letter"],
    [d => { d.events[0].payload.amount = { type: 'number', min: 0, max: 1, step: 0.1 }; }, "event 'swingChanged', field 'amount': 'step' is not part of a number"],
    [d => { d.calls[0].results = {}; }, "call 'setSwing': 'results' is not part of a call"],
    [d => { delete d.calls[0].result; }, "call 'setSwing' needs params and result, each an object of named values"],
    [d => { d.schemaVersion = 2; }, 'schemaVersion must be 1'],
    [d => { d.call = []; }, "'call' is not part of a declaration, which holds schemaVersion, calls and events"],
    [d => d.events.push({ name: 'swingChanged', payload: {} }), "event 'swingChanged' is declared twice"],
    [d => { d.calls[2].name = 'raise'; }, "call 'raise' has the name the silent stand-in uses to raise events"],
    [d => { d.calls[2].name = 'onSwingChanged'; }, "call 'onSwingChanged' has the name of the subscription to event 'swingChanged'"],
    [d => { d.calls[2] = 'clear'; }, "call 'undefined' must be an object"],
    [d => { d.calls[0].params.amount = 'number'; }, "call 'setSwing', parameter 'amount': type 'undefined' is not one of"],
    [d => { d.calls[0].params.amount = { type: 'constructor' }; }, "call 'setSwing', parameter 'amount': type 'constructor' is not one of"],
    [d => { d.calls[0].params.amount = { type: ['integer'], min: 'a', max: 'b' }; }, "call 'setSwing', parameter 'amount': type 'integer' is not one of"],
    ...['then', 'toString', 'constructor', 'valueOf', 'hasOwnProperty'].map(name =>
      [d => { d.calls[2].name = name; }, `call '${name}' is a name every JavaScript object already has`]),
    [d => { d.calls[0].params = { then: unit }; }, "call 'setSwing', parameter 'then' is a name every JavaScript object already has"],
    [d => { d.calls = [null]; }, "call 'undefined' must be an object"],
    [d => { d.calls[0].params = { notEq: unit }; }, "call 'setSwing', parameter 'notEq' is a reserved word in JavaScript, C++ or Rust"],
    [d => { d.calls[2].name = 'andEq'; }, "call 'andEq' is a reserved word in JavaScript, C++ or Rust"],
    ...['errno', 'assert', 'stdin', 'stdout', 'stderr'].map(name =>
      [d => { d.calls[2].name = name; }, `call '${name}' is a reserved word in JavaScript, C++ or Rust`]),
    [d => { d.calls[0].params.amount = { type: 'number', min: 0, max: 1e20 }; }, "call 'setSwing', parameter 'amount': a number's limits are within 9007199254740992 either side of zero"],
    [d => { d.calls[0].params = []; }, "call 'setSwing' needs params and result"],
    [d => { d.events = [{}]; }, "event 'undefined' needs payload"],
    [d => { d.calls = {}; }, 'calls and events must each be a list'],
    [d => { d.calls[1].params.name = { type: 'text', maxLength: 5000 }; }, "call 'renamePattern', parameter 'name': maxLength is a whole number from 1 to 4096"],
  ];
  for (const [change, reason] of cases)
    assert.ok(refusal(change).includes(reason), `${reason}\n  got: ${refusal(change)}`);
  assert.doesNotThrow(() => validate(declaration()));
});

test('a product may not redefine a built-in call or event', () => {
  assert.match(refusal(d => { d.calls[0].name = 'noteOn'; }, { builtIn }), /call 'noteOn' redefines a built-in call/);
  assert.match(refusal(d => { d.events[0].name = 'noteOn'; }, { builtIn }), /event 'noteOn' has the name of a built-in call/);
  const withEvent = { ...builtIn, events: [{ name: 'stateChanged', payload: {} }] };
  assert.match(refusal(d => { d.calls[0].name = 'stateChanged'; }, { builtIn: withEvent }), /call 'stateChanged' has the name of a built-in event/);
  assert.match(refusal(d => { d.events[0].name = 'stateChanged'; }, { builtIn: withEvent }), /event 'stateChanged' redefines a built-in event/);
  assert.match(refusal(d => { d.calls[0].name = 'onStateChanged'; }, { builtIn: withEvent }),
    /call 'onStateChanged' has the name of the subscription to event 'stateChanged'/);
  assert.match(refusal(d => { d.events[0].name = 'teOn'; }, { builtIn: { ...builtIn, calls: [{ name: 'onTeOn', params: {}, result: {} }] } }),
    /call 'onTeOn' has the name of the subscription to event 'teOn'/);
  assert.doesNotThrow(() => validate(declaration(), { builtIn }));
});

test('a call reaches the backend with exactly its arguments and returns exactly its result', async () => {
  const { client } = await generated();
  const seen = [];
  const backend = {
    getNativeFunction: name => async args => { seen.push([name, args]); return { ok: true, result: { name: `${args.name}!` } }; },
    addEventListener: () => 0, removeEventListener: () => {},
  };
  const bindings = client.createBindings(backend);
  assert.deepEqual(await bindings.renamePattern({ slot: 15, name: 'verse', pinned: true }), { name: 'verse!' });
  assert.deepEqual(seen, [['renamePattern', { slot: 15, name: 'verse', pinned: true }]]);
  assert.deepEqual(Object.keys(bindings).sort(), ['clear', 'onSwingChanged', 'renamePattern', 'setSwing']);
});

test('the client refuses bad arguments with a stable code and sends nothing', async () => {
  const { client } = await generated();
  let sent = 0;
  const bindings = client.createBindings({ getNativeFunction: () => async () => { sent += 1; return { ok: true, result: {} }; },
    addEventListener: () => 0, removeEventListener: () => {} });
  const cases = [
    [bindings.setSwing({ amount: 1.5 }), errorCodes.outOfRange],
    [bindings.setSwing({ amount: Number.NaN }), errorCodes.wrongType],
    [bindings.setSwing({ amount: '0.5' }), errorCodes.wrongType],
    [bindings.setSwing({}), errorCodes.missingArgument],
    [bindings.setSwing(), errorCodes.missingArgument],
    [bindings.clear(null), errorCodes.notAnObject],
    [bindings.setSwing({ amount: 0.5, extra: 1 }), errorCodes.unknownArgument],
    [bindings.renamePattern({ slot: 1.5, name: 'a', pinned: false }), errorCodes.wrongType],
    [bindings.renamePattern({ slot: 16, name: 'a', pinned: false }), errorCodes.outOfRange],
    [bindings.renamePattern({ slot: 1, name: 'ninechars', pinned: false }), errorCodes.tooLong],
    [bindings.renamePattern({ slot: 1, name: 'éééé\u00e9', pinned: false }), errorCodes.tooLong],
    [bindings.renamePattern({ slot: 1, name: 'a', pinned: 1 }), errorCodes.wrongType],
    [bindings.renamePattern({ slot: 1, name: '\ud800', pinned: true }), errorCodes.wrongType],
    [bindings.renamePattern({ slot: 1, name: 'a\u0000b', pinned: true }), errorCodes.wrongType],
    [bindings.clear({ b: 1, 1: 2 }), errorCodes.unknownArgument],
    [bindings.renamePattern({ slot: 2 ** 40, name: 'a', pinned: true }), errorCodes.outOfRange],
    [bindings.setSwing({ amount: Infinity }), errorCodes.wrongType],
    [bindings.setSwing(null), errorCodes.notAnObject],
    [bindings.setSwing([0.5]), errorCodes.notAnObject],
    [bindings.clear(new Date()), errorCodes.notAnObject],
    [bindings.clear(new Map()), errorCodes.notAnObject],
    [bindings.setSwing(Object.create({ amount: 0.5 })), errorCodes.notAnObject],
    // The order of the checks is part of the contract: an undeclared name, then a missing one, then each value in
    // the declaration's order.
    [bindings.renamePattern({ slot: 99, extra: 1 }), errorCodes.unknownArgument],
    [bindings.renamePattern({ slot: 99 }), errorCodes.missingArgument],
    [bindings.renamePattern({ slot: 99, name: 'far too long a name', pinned: 0 }), errorCodes.outOfRange],
  ];
  for (const [call, code] of cases) assert.equal(await codeOf(call), code);
  // Of several undeclared names the first by code point is named, whatever order they were written in: a page
  // lists whole-number names first and sorts by UTF-16 unit, which puts U+1F3B9 before U+FFFD.
  const named = async values => { try { await bindings.clear(values); } catch (error) { return error.message; } return 'accepted'; };
  assert.equal(await named({ b: 1, a: 2 }), "clear: 'a' is not declared");
  assert.equal(await named({ a: 1, 2: 2 }), "clear: '2' is not declared");
  assert.equal(await named({ ab: 1, a: 2 }), "clear: 'a' is not declared");
  assert.equal(await named({ '\u{1F3B9}': 1, '\uFFFD': 2 }), "clear: '\uFFFD' is not declared");
  assert.equal(sent, 0);
  assert.equal(client.errorCodes.outOfRange, errorCodes.outOfRange);
});

test('a refusal or a wrong result from the host reaches the page as an error with its code', async () => {
  const { client } = await generated();
  const answering = answer => client.createBindings({ getNativeFunction: () => async () => answer,
    addEventListener: () => 0, removeEventListener: () => {} });
  assert.equal(await codeOf(answering({ ok: false, error: { code: errorCodes.unknownCall, message: 'no such call' } }).clear({})), errorCodes.unknownCall);
  assert.equal(await codeOf(answering({ ok: true, result: { amount: 7 } }).setSwing({ amount: 0.5 })), errorCodes.badResult);
  assert.equal(await codeOf(answering(undefined).clear({})), errorCodes.badResult);
  for (const odd of [{ ok: false, error: 'boom' }, { ok: false, error: {} }, { ok: false }, { ok: false, error: { code: 7 } }])
    assert.equal(await codeOf(answering(odd).clear({})), errorCodes.badResult, JSON.stringify(odd));
});

test('a call with no parameters takes no argument, and the host still receives an object', async () => {
  const { client, silent } = await generated();
  const seen = [];
  const bindings = client.createBindings({ getNativeFunction: name => async args => { seen.push([name, args]); return { ok: true, result: {} }; },
    addEventListener: () => 0, removeEventListener: () => {} });
  assert.deepEqual(await bindings.clear(), {});
  assert.deepEqual(await bindings.clear({}), {});
  assert.deepEqual(seen, [['clear', {}], ['clear', {}]]);
  assert.deepEqual(await silent.createSilentBindings().clear(), {});
  assert.equal(await codeOf(bindings.clear({ extra: 1 })), errorCodes.unknownArgument);
});

test('the bindings can be awaited and returned from an async function', async () => {
  const { silent } = await generated();
  const bindings = await (async () => silent.createSilentBindings())();
  assert.deepEqual(await bindings.clear({}), {});
});

test('the stand-in ignores an implementation it would only inherit', async () => {
  const { silent } = await generated();
  const inherited = Object.create({ clear: () => ({ unexpected: true }) });
  assert.deepEqual(await silent.createSilentBindings(inherited).clear({}), {});
});

test('an event payload that is not as declared does not reach the listener and is reported', async () => {
  const { client } = await generated();
  const listeners = [];
  const faults = [];
  const backend = { getNativeFunction: () => async () => ({ ok: true, result: {} }),
    addEventListener: (name, listener) => listeners.push(listener), removeEventListener: () => {} };
  const received = [];
  client.createBindings(backend, { onBadEvent: fault => faults.push(fault.code) }).onSwingChanged(payload => received.push(payload));
  listeners[0]({ amount: 5 });
  listeners[0]({ amount: 0.5 });
  assert.deepEqual(received, [{ amount: 0.5 }]);
  assert.deepEqual(faults, [errorCodes.badEvent]);
  client.createBindings(backend).onSwingChanged(payload => received.push(payload));
  assert.doesNotThrow(() => listeners[1]({ amount: 5 }));
  assert.equal(received.length, 1);
});

test('a repeated name inside one object of the declaration is refused, though JSON would keep the last', async () => {
  const folder = newFolder();
  const file = path.join(folder, 'bindings.json');
  const cases = [
    ['{"schemaVersion":1,"calls":[{"name":"a","params":{"x":{"type":"boolean"},"x":{"type":"boolean"}},"result":{}}],"events":[]}', /bindings\.json repeats the name 'x'/],
    ['{"schemaVersion":1,"calls":[],"events":[],"events":[]}', /bindings\.json repeats the name 'events'/],
  ];
  for (const [text, reason] of cases) {
    writeFileSync(file, text);
    const run = spawnSync(process.execPath, [generator, file], { encoding: 'utf8' });
    assert.equal(run.status, 1);
    assert.match(run.stderr, reason);
    assert.equal(existsSync(path.join(folder, DEFAULT_OUT)), false);
  }
  writeFileSync(file, '{"schemaVersion":1,"calls":[{"name":"a","params":{"x":{"type":"text","maxLength":4}},"result":{"x":{"type":"text","maxLength":4}}}],"events":[{"name":"b","payload":{"x":{"type":"boolean"}}}]}');
  assert.equal(spawnSync(process.execPath, [generator, file], { encoding: 'utf8' }).status, 0, 'the same name in different objects is fine');
});

test('a subscribed page receives exactly the payload of an event, until it unsubscribes', async () => {
  const { silent } = await generated();
  const bindings = silent.createSilentBindings();
  const received = [];
  const stop = bindings.onSwingChanged(payload => received.push(payload));
  bindings.raise('swingChanged', { amount: 0.25 });
  stop();
  bindings.raise('swingChanged', { amount: 0.75 });
  assert.deepEqual(received, [{ amount: 0.25 }]);
  assert.throws(() => bindings.raise('swingChanged', { amount: 2 }), error => error.code === errorCodes.outOfRange);
  assert.throws(() => bindings.raise('tempoChanged', {}), error => error.code === errorCodes.unknownEvent);
});

test('the stand-in refuses what the host refuses, and answers a valid call', async () => {
  const { silent } = await generated();
  const calls = [];
  const backend = silent.createSilentBackend({ setSwing: args => { calls.push(args); return { amount: args.amount / 2 }; } });
  assert.deepEqual(await backend.getNativeFunction('setSwing')({ amount: 3 }),
    { ok: false, error: { code: errorCodes.outOfRange, message: "setSwing: 'amount' must be from 0 to 1" } });
  assert.equal((await backend.getNativeFunction('setTempo')({})).error.code, errorCodes.unknownCall);
  assert.equal((await backend.getNativeFunction('renamePattern')({ slot: 1, name: 'toolongname', pinned: true })).error.code, errorCodes.tooLong);
  assert.deepEqual(calls, [], 'a refused call does not reach the implementation');

  const bindings = silent.createSilentBindings({ setSwing: args => ({ amount: args.amount / 2 }) });
  assert.deepEqual(await bindings.setSwing({ amount: 0.5 }), { amount: 0.25 });
  assert.deepEqual(await bindings.renamePattern({ slot: 0, name: 'a', pinned: false }), { name: '' }, 'a call with no implementation answers the least value of each field');
  assert.deepEqual(await bindings.clear({}), {});
  assert.deepEqual(await silent.createSilentBackend().getNativeFunction('clear')(), { ok: true, result: {} }, 'no values is an empty object, as for the host');
});

test('generation writes marked files, and writes none for a declaration that is not valid', async () => {
  const { folder, file } = await generated();
  for (const name of Object.values(generatedFiles))
    assert.ok(readFileSync(path.join(folder, DEFAULT_OUT, name), 'utf8').startsWith(`// ${GENERATED_NOTICE}`), name);

  const bad = newFolder();
  const badFile = path.join(bad, 'bindings.json');
  const changed = declaration();
  changed.calls[0].params.amount = { type: 'number' };
  writeFileSync(badFile, JSON.stringify(changed));
  const run = spawnSync(process.execPath, [generator, badFile], { encoding: 'utf8' });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /call 'setSwing', parameter 'amount': a number needs min and max/);
  assert.equal(existsSync(path.join(bad, DEFAULT_OUT)), false);

  writeFileSync(badFile, '{ not json');
  const unreadable = spawnSync(process.execPath, [generator, badFile], { encoding: 'utf8' });
  assert.equal(unreadable.status, 1);
  assert.match(unreadable.stderr, /bindings\.json is not valid JSON/);
  assert.equal(spawnSync(process.execPath, [generator], { encoding: 'utf8' }).status, 2);
  assert.equal(spawnSync(process.execPath, [generator, badFile, '--unknown'], { encoding: 'utf8' }).status, 2);
  const missing = spawnSync(process.execPath, [generator, path.join(bad, 'none.json')], { encoding: 'utf8' });
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /none\.json cannot be read/);

  const elsewhere = path.join(bad, 'elsewhere');
  writeFileSync(badFile, JSON.stringify(declaration()));
  execFileSync(process.execPath, [generator, badFile, '--out', elsewhere]);
  assert.ok(existsSync(path.join(elsewhere, generatedFiles.client)));
  writeFileSync(path.join(elsewhere, generatedFiles.silent), 'edited');
  const moved = spawnSync(process.execPath, [generator, badFile, '--out', elsewhere, '--check'], { encoding: 'utf8' });
  assert.equal(moved.status, 1);
  assert.match(moved.stderr, /bindings\.json' --out '.*elsewhere'/);
  assert.equal(readFileSync(path.join(elsewhere, generatedFiles.silent), 'utf8'), 'edited', 'a check writes nothing');
});

test('the C and Rust records are laid out alike, with their sizes and offsets asserted on both sides', async () => {
  const { folder } = await generated();
  const text = name => readFileSync(path.join(folder, DEFAULT_OUT, name), 'utf8');
  const abi = text(generatedFiles.abi), rust = text(generatedFiles.rust), host = text(generatedFiles.host);
  // renamePattern's parameters: slot, an int at 0; name, a pointer and length at 8; pinned, a bool at 24; 32 in all.
  for (const line of ['DANDRUM_SCREEN_ASSERT(sizeof(dandrum_screen_params_rename_pattern) == 32,',
    'DANDRUM_SCREEN_ASSERT(offsetof(dandrum_screen_params_rename_pattern, v_slot) == 0,',
    'DANDRUM_SCREEN_ASSERT(offsetof(dandrum_screen_params_rename_pattern, v_name) == 8,',
    'DANDRUM_SCREEN_ASSERT(offsetof(dandrum_screen_params_rename_pattern, v_pinned) == 24,',
    'uint32_t dandrum_screen_call_rename_pattern(const dandrum_screen_params_rename_pattern* params, dandrum_screen_result_rename_pattern* result);',
    'uint32_t dandrum_screen_call_clear(void);'])
    assert.ok(abi.includes(line), line);
  for (const line of ['const _: () = assert!(size_of::<RenamePatternParamsAbi>() == 32);',
    'const _: () = assert!(offset_of!(RenamePatternParamsAbi, name) == 8);',
    'const _: () = assert!(offset_of!(RenamePatternParamsAbi, pinned) == 24);',
    '#[path = "../core/src/calls/rename_pattern.rs"]',
    'pub unsafe extern "C" fn dandrum_screen_call_clear() -> u32 {',
    "pub struct RenamePatternArgs<'a> {", 'pub struct SetSwingArgs {',
    "let implementation: for<'a> fn(RenamePatternArgs<'a>) -> RenamePatternReply = call_rename_pattern::rename_pattern;"])
    assert.ok(rust.includes(line), line);
  for (const line of ['inline constexpr const char* call_renamePattern = "renamePattern";', 'inline constexpr const char* event_swingChanged = "swingChanged";',
    `inline constexpr const char* outOfRange = "${errorCodes.outOfRange}";`, '{ "amount", Type::number, 0e+0, 1e+0, 0, "from 0 to 1" },',
    '{ "name", Type::text, 0e+0, 0e+0, 8, "at most 8 bytes" },'])
    assert.ok(host.includes(line), line);

  const elsewhere = spawnSync(process.execPath, [generator, path.join(folder, 'bindings.json'), '--rust-calls', '../../rust/calls'], { encoding: 'utf8' });
  assert.equal(elsewhere.status, 0);
  assert.ok(text(generatedFiles.rust).includes('#[path = "../../rust/calls/set_swing.rs"]'));
  const stale = spawnSync(process.execPath, [generator, path.join(folder, 'bindings.json'), '--check'], { encoding: 'utf8' });
  assert.match(stale.stderr, /bindings\.rs is not what/, 'the folder of the call files is part of what is generated');
  assert.equal(spawnSync(process.execPath, [generator, path.join(folder, 'bindings.json'), '--rust-calls', '../../rust/calls', '--check']).status, 0);
});

test('events cross to the host as records laid out alike on both sides, through one queue of a fixed size', async () => {
  const source = declaration();
  source.events.push({ name: 'patternRenamed', payload: { pinned: { type: 'boolean' }, name: { type: 'text', maxLength: 8 }, slot: { type: 'integer', min: 0, max: 15 } } },
    { name: 'cleared', payload: {} });
  const { folder } = await generated(source);
  const text = name => readFileSync(path.join(folder, DEFAULT_OUT, name), 'utf8');
  const abi = text(generatedFiles.abi), rust = text(generatedFiles.rust), host = text(generatedFiles.host);
  // The room for one event: swingChanged's number at 0; patternRenamed's record at 8, holding a bool at 0, room
  // for text at 8 and an int at 24, 32 in all; so 40 in all. An event with no payload needs no room.
  for (const line of [`enum { DANDRUM_SCREEN_EVENT_QUEUE_CAPACITY = ${EVENT_QUEUE_CAPACITY} };`,
    'enum { DANDRUM_SCREEN_EVENT_NONE = 0, DANDRUM_SCREEN_EVENT_SWING_CHANGED = 1, DANDRUM_SCREEN_EVENT_PATTERN_RENAMED = 2, DANDRUM_SCREEN_EVENT_CLEARED = 3 };',
    'DANDRUM_SCREEN_ASSERT(sizeof(dandrum_screen_payload_pattern_renamed) == 32,',
    'DANDRUM_SCREEN_ASSERT(offsetof(dandrum_screen_payload_pattern_renamed, v_name) == 8,',
    'DANDRUM_SCREEN_ASSERT(offsetof(dandrum_screen_payload_pattern_renamed, v_slot) == 24,',
    'DANDRUM_SCREEN_ASSERT(sizeof(dandrum_screen_event) == 40,',
    'DANDRUM_SCREEN_ASSERT(offsetof(dandrum_screen_event, event_swing_changed) == 0,',
    'DANDRUM_SCREEN_ASSERT(offsetof(dandrum_screen_event, event_pattern_renamed) == 8,',
    'uint32_t dandrum_screen_take_event(dandrum_screen_event* room);'])
    assert.ok(abi.includes(line), line);
  assert.doesNotMatch(abi, /payload_cleared|event_cleared/);
  for (const line of [`pub const EVENT_QUEUE_CAPACITY: usize = ${EVENT_QUEUE_CAPACITY};`,
    'const _: () = assert!(size_of::<PatternRenamedPayloadAbi>() == 32);',
    'const _: () = assert!(offset_of!(PatternRenamedPayloadAbi, slot) == 24);',
    'const _: () = assert!(size_of::<EventAbi>() == 40);',
    'const _: () = assert!(offset_of!(EventAbi, pattern_renamed) == 8);',
    'pub fn raise_swing_changed(event: SwingChangedEvent) -> Result<(), RaiseError> {',
    'pub fn raise_pattern_renamed(event: PatternRenamedEvent) -> Result<(), RaiseError> {',
    'pub fn raise_cleared() -> Result<(), RaiseError> {',
    'pub unsafe extern "C" fn dandrum_screen_take_event(room: *mut EventAbi) -> u32 {'])
    assert.ok(rust.includes(line), line);
  for (const line of ['void drainEvents (Emit&& emit)', 'case DANDRUM_SCREEN_EVENT_PATTERN_RENAMED:', 'name = events::event_cleared;'])
    assert.ok(host.includes(line), line);

  // A declaration with no events has no queue, and its host's drain does nothing.
  const none = declaration();
  none.events = [];
  const without = await generated(none);
  const read = name => readFileSync(path.join(without.folder, DEFAULT_OUT, name), 'utf8');
  assert.doesNotMatch(read(generatedFiles.abi), /take_event/);
  assert.doesNotMatch(read(generatedFiles.rust), /take_event|RaiseError/);
  assert.match(read(generatedFiles.host), /void drainEvents \(Emit&& emit\)/);
  assert.doesNotMatch(read(generatedFiles.host), /take_event/);

  // Events that all have no payload are taken with no room at all.
  none.events = [{ name: 'cleared', payload: {} }];
  const bare = await generated(none);
  assert.ok(readFileSync(path.join(bare.folder, DEFAULT_OUT, generatedFiles.abi), 'utf8').includes('uint32_t dandrum_screen_take_event(void);'));
});

test('calls the host answers itself are generated as one C++ header, and nothing else is written', async () => {
  const folder = newFolder();
  const file = path.join(folder, 'screen-bindings.json');
  writeFileSync(file, JSON.stringify(declaration()));
  const run = (...options) => spawnSync(process.execPath, [generator, file, '--host-implemented', ...options], { encoding: 'utf8' });
  assert.equal(run().status, 0);
  assert.deepEqual(readdirSync(path.join(folder, DEFAULT_OUT)), [HOST_IMPLEMENTED_FILE]);
  const header = readFileSync(path.join(folder, DEFAULT_OUT, HOST_IMPLEMENTED_FILE), 'utf8');
  assert.ok(header.startsWith(`// ${GENERATED_NOTICE}`));
  for (const line of ['namespace dandrum::screen_calls', 'struct RenamePatternArgs', '    juce::String v_name;', '    bool v_pinned {};',
    'struct ClearArgs {};', '    virtual Outcome<RenamePatternReply> call_renamePattern (const RenamePatternArgs& args) = 0;',
    'inline juce::var dispatch (Handler& handler, const juce::String& call, const juce::var& values)',
    `inline constexpr const char* refused = "${errorCodes.refused}";`,
    'return detail::refusal (codes::refused, juce::String (calls::call_setSwing) + ": " + refused->message);',
    'struct SwingChangedEvent', 'inline std::optional<juce::var> payloadOf (const SwingChangedEvent& event)',
    '[[nodiscard]] Options withCalls (Options options, Handler& handler)'])
    assert.ok(header.includes(line), line);
  assert.doesNotMatch(header, /bindings_abi|dandrum_screen_call_/, 'nothing in it reaches Rust');

  assert.equal(run('--check').status, 0);
  writeFileSync(path.join(folder, DEFAULT_OUT, HOST_IMPLEMENTED_FILE), `${header}// edited\n`);
  const edited = run('--check');
  assert.equal(edited.status, 1);
  assert.match(edited.stderr, /ScreenCalls\.h is not what .*screen-bindings\.json generates/);
  assert.ok(edited.stderr.includes('--host-implemented'), 'the command to run again names the mode');

  const printed = run('--print');
  assert.equal(printed.status, 0);
  assert.deepEqual(Object.keys(JSON.parse(printed.stdout)), [HOST_IMPLEMENTED_FILE]);
  assert.equal(JSON.parse(printed.stdout)[HOST_IMPLEMENTED_FILE], header, 'printing gives the text and leaves the edited file alone');
  assert.ok(readFileSync(path.join(folder, DEFAULT_OUT, HOST_IMPLEMENTED_FILE), 'utf8').endsWith('// edited\n'));
});

test('Dandrum\'s own screen calls may not be redefined by a product, and each is named in the refusal', () => {
  const builtInFile = fileURLToPath(new URL('../../src/juce-web/screen-bindings.json', import.meta.url));
  const ownCalls = JSON.parse(readFileSync(builtInFile, 'utf8'));
  assert.deepEqual(ownCalls.calls.map(call => call.name), ['noteOn', 'noteOff', 'noteHeartbeat', 'getState', 'getControl', 'setControl']);
  const folder = newFolder();
  const file = path.join(folder, 'bindings.json');
  for (const call of ownCalls.calls) {
    writeFileSync(file, JSON.stringify({ schemaVersion: 1, calls: [{ name: call.name, params: {}, result: {} }], events: [] }));
    const run = spawnSync(process.execPath, [generator, file, '--built-in', builtInFile], { encoding: 'utf8' });
    assert.equal(run.status, 1, call.name);
    assert.ok(run.stderr.includes(`call '${call.name}' redefines a built-in call`), run.stderr);
    assert.equal(existsSync(path.join(folder, DEFAULT_OUT)), false, 'nothing is written');
  }
  for (const event of ownCalls.events) {
    writeFileSync(file, JSON.stringify({ schemaVersion: 1, calls: [], events: [{ name: event.name, payload: {} }] }));
    const run = spawnSync(process.execPath, [generator, file, '--built-in', builtInFile], { encoding: 'utf8' });
    assert.equal(run.status, 1, event.name);
    assert.ok(run.stderr.includes(`event '${event.name}' redefines a built-in event`), run.stderr);
  }
  const current = spawnSync(process.execPath, [generator, builtInFile, '--host-implemented', '--check'], { encoding: 'utf8' });
  assert.equal(current.status, 0, current.stderr);
});

test('the example in the documentation generates, and its page and Rust excerpts name what is generated', async () => {
  const document = readFileSync(fileURLToPath(new URL('../../docs/screen-bindings.md', import.meta.url)), 'utf8');
  const examples = [...document.matchAll(/```json\n([\s\S]*?)```/g)].map(match => match[1]);
  assert.equal(examples.length, 1, 'the document holds one declaration');
  const folder = newFolder();
  const file = path.join(folder, 'bindings.json');
  writeFileSync(file, examples[0]);
  const builtInFile = fileURLToPath(new URL('../../src/juce-web/screen-bindings.json', import.meta.url));
  const run = spawnSync(process.execPath, [generator, file, '--built-in', builtInFile], { encoding: 'utf8' });
  assert.equal(run.status, 0, run.stderr);
  const text = name => readFileSync(path.join(folder, DEFAULT_OUT, name), 'utf8');
  for (const name of ['SetSwingArgs', 'SetSwingReply', 'SwingChangedEvent', 'raise_swing_changed', 'RaiseError', 'NotAsDeclared', 'QueueFull'])
    assert.ok(document.includes(name) && text(generatedFiles.rust).includes(name), `the Rust the document shows exists: ${name}`);
  assert.ok(text(generatedFiles.rust).includes('#[path = "../core/src/calls/set_swing.rs"]'), 'the call file is where the document says');
  const silent = await import(pathToFileURL(path.join(folder, DEFAULT_OUT, generatedFiles.silent)).href);
  const bindings = silent.createSilentBindings({ setSwing: ({ amount }) => ({ amount }) });
  assert.deepEqual(await bindings.setSwing({ amount: 0.6 }), { amount: 0.6 });
  assert.equal(typeof bindings.onSwingChanged, 'function');
  assert.deepEqual(await bindings.noteOn({ note: 60, velocity: 0.8 }), {}, 'with Dandrum\'s own calls beside its own');
  for (const code of Object.values(errorCodes)) assert.ok(document.includes(`\`${code}\``), `the document explains the code ${code}`);
  const own = JSON.parse(readFileSync(builtInFile, 'utf8'));
  for (const entry of [...own.calls, ...own.events]) assert.ok(document.includes(`\`${entry.name}\``), `the document lists ${entry.name}`);
  assert.ok(document.includes(`queue of ${EVENT_QUEUE_CAPACITY}`), 'the document gives the size of the event queue');
});

test('the check names a stale or hand-edited file and the command that regenerates it', async () => {
  const { folder, file } = await generated();
  const check = () => spawnSync(process.execPath, [generator, file, '--check'], { encoding: 'utf8' });
  assert.equal(check().status, 0);

  const client = path.join(folder, DEFAULT_OUT, generatedFiles.client);
  writeFileSync(client, `${readFileSync(client, 'utf8')}// edited by hand\n`);
  const edited = check();
  assert.equal(edited.status, 1);
  assert.match(edited.stderr, /generated\/bindings\.mjs is not what .*bindings\.json generates/);
  assert.ok(edited.stderr.includes(`Run: ${COMMAND} `));
  assert.doesNotMatch(edited.stderr, /silent-bindings\.mjs/);

  execFileSync(process.execPath, [generator, file]);
  const changed = declaration();
  changed.calls.push({ name: 'undo', params: {}, result: {} });
  writeFileSync(file, JSON.stringify(changed));
  const stale = check();
  assert.equal(stale.status, 1);
  assert.match(stale.stderr, /generated\/bindings\.mjs is not what/);

  rmSync(path.join(folder, DEFAULT_OUT, generatedFiles.silent));
  const missing = check();
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /generated\/silent-bindings\.mjs is missing/);
  assert.equal(existsSync(path.join(folder, DEFAULT_OUT, generatedFiles.silent)), false, 'a check writes nothing');
  assert.ok(missing.stderr.includes(`Run: ${COMMAND} '`), 'a path with a space is quoted in the command');

  // A path a shell would change is quoted so that it is taken as written.
  const odd = path.join(newFolder(), "it's $HOME `here`");
  mkdirSync(odd);
  writeFileSync(path.join(odd, 'bindings.json'), JSON.stringify(declaration()));
  const named = spawnSync(process.execPath, [generator, path.join(odd, 'bindings.json'), '--check'], { encoding: 'utf8' });
  assert.equal(named.status, 1);
  const command = named.stderr.split('\n')[0].split('Run: ')[1];
  const shell = spawnSync('sh', ['-c', `printf '%s\\n' ${command.slice(COMMAND.length)}`], { encoding: 'utf8' });
  assert.equal(shell.stdout.trim(), path.relative(process.cwd(), path.join(odd, 'bindings.json')), 'a shell reads the path back unchanged');
});

test('a declaration nested too deeply to read is refused as one, not with the reader\'s own failure', () => {
  const folder = newFolder();
  const file = path.join(folder, 'bindings.json');
  const depth = 200000;
  writeFileSync(file, `{"schemaVersion":1,"calls":${'['.repeat(depth)}${']'.repeat(depth)},"events":[]}`);
  const run = spawnSync(process.execPath, [generator, file], { encoding: 'utf8' });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /^generate-screen-bindings: .*bindings\.json is nested too deeply to be a declaration\n$/);
});

test('the built-in declaration is held to the same rules as a product\'s', () => {
  const broken = { schemaVersion: 1, calls: [{ name: 'Note-On', params: {}, result: {} }], events: [] };
  assert.throws(() => validate(declaration(), { builtIn: broken }), /the built-in declaration: call 'Note-On': a name is letters and digits/);
  assert.throws(() => validate(declaration(), { builtIn: { calls: [] } }), /the built-in declaration: schemaVersion must be 1/);
});

test('a built-in declaration given on the command line is enforced and its calls are generated too', async () => {
  const folder = newFolder();
  mkdirSync(path.join(folder, 'product'));
  const builtInFile = path.join(folder, 'built-in.json');
  const file = path.join(folder, 'product', 'bindings.json');
  writeFileSync(builtInFile, JSON.stringify(builtIn));
  writeFileSync(file, JSON.stringify(declaration()));
  execFileSync(process.execPath, [generator, file, '--built-in', builtInFile]);
  const silent = await import(pathToFileURL(path.join(folder, 'product', DEFAULT_OUT, generatedFiles.silent)).href);
  const bindings = silent.createSilentBindings();
  assert.deepEqual(await bindings.noteOn({ note: 60 }), {});
  assert.equal(await codeOf(bindings.noteOn({ note: 128 })), errorCodes.outOfRange);

  const clash = declaration();
  clash.calls[0].name = 'noteOn';
  writeFileSync(file, JSON.stringify(clash));
  const run = spawnSync(process.execPath, [generator, file, '--built-in', builtInFile], { encoding: 'utf8' });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /call 'noteOn' redefines a built-in call/);

  writeFileSync(file, JSON.stringify(declaration()));
  for (const [text, reason] of [['null', /built-in\.json: schemaVersion must be 1/], [JSON.stringify({ ...builtIn, calls: [{ name: 'class', params: {}, result: {} }] }), /built-in\.json: call 'class' is a reserved word/]]) {
    writeFileSync(builtInFile, text);
    const faulty = spawnSync(process.execPath, [generator, file, '--built-in', builtInFile], { encoding: 'utf8' });
    assert.equal(faulty.status, 1);
    assert.match(faulty.stderr, reason);
  }
});

test('each call has a starter for its Rust file: the function to write, and a test that fails until it is written', () => {
  const folder = newFolder();
  const file = path.join(folder, 'bindings.json');
  const source = declaration();
  source.calls.push({ name: 'describeAll', params: { on: { type: 'boolean' }, slot: { type: 'integer', min: -2, max: 3 }, amount: { type: 'number', min: 0.5, max: 1 }, label: { type: 'text', maxLength: 8 } }, result: {} });
  writeFileSync(file, JSON.stringify(source));
  const files = starters(file);
  assert.deepEqual(Object.keys(files), ['set_swing.rs', 'rename_pattern.rs', 'clear.rs', 'describe_all.rs'], 'one file for each call, named as the generated Rust names it');

  assert.equal(files['set_swing.rs'], `use crate::bindings::{SetSwingArgs, SetSwingReply};

/// Answers \`setSwing\` from the product's screen. Write what it does: the test below fails until then.
pub fn set_swing(args: SetSwingArgs) -> SetSwingReply {
    let _ = args;
    todo!("write what setSwing answers")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_swing_answers_what_the_screen_needs() {
        // Give the call the values a screen would send, and assert on what it answers.
        let _reply = set_swing(SetSwingArgs { amount: 0.0 });
    }
}
`);
  assert.equal(files['clear.rs'], `/// Answers \`clear\` from the product's screen. Write what it does: the test below fails until then.
pub fn clear() {
    todo!("write what clear does")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_does_what_the_screen_needs() {
        // Assert on what the call changes.
        clear();
    }
}
`);
  assert.match(files['describe_all.rs'], /^use crate::bindings::DescribeAllArgs;\n/, 'a call that answers nothing names no reply');
  assert.match(files['describe_all.rs'], /pub fn describe_all\(args: DescribeAllArgs\) \{/);
  assert.ok(files['describe_all.rs'].includes('describe_all(DescribeAllArgs { on: false, slot: -2, amount: 0.5, label: "" });'),
    'the test gives each value at the low end of its declared range');
  assert.ok(files['rename_pattern.rs'].includes('let _reply = rename_pattern(RenamePatternArgs {'));

  const printed = spawnSync(process.execPath, [generator, file, '--starters'], { encoding: 'utf8' });
  assert.equal(printed.status, 0, printed.stderr);
  assert.deepEqual(JSON.parse(printed.stdout), files, 'the command prints the same starters');
  assert.equal(existsSync(path.join(folder, DEFAULT_OUT)), false, 'and writes nothing');
});
