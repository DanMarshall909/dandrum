// The starter instrument's own generated page client plays its own patch: a call goes from the client through
// the generated dispatch to the product's processor, and the sound that comes back is the patch's. The host
// program stands where the web view stands; nothing else is replaced.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { after, test } from 'node:test';

import { createBindings, errorCodes } from '../../products/starter-instrument/generated/bindings.mjs';

const [hostProgram, title, patch] = [process.env.DANDRUM_PRODUCT_SCREEN_HOST, process.env.DANDRUM_PRODUCT_TITLE, process.env.DANDRUM_PRODUCT_PATCH];
assert.ok(hostProgram && title && patch, 'DANDRUM_PRODUCT_SCREEN_HOST, DANDRUM_PRODUCT_TITLE and DANDRUM_PRODUCT_PATCH name the host, the title and the patch');

// The starter instrument (products/starter-instrument/patch.yaml): a sine with an envelope, whose samples can be
// worked out without the engine. A voice's note is a ratio of 1 at note 60, which sounds at 220 Hz.
const sampleRate = 48000, blockSize = 64, baseNote = 60, baseHz = 220;
const defaultLevel = 0.25, attackFrames = 240, comparedFrames = 1216;
const tolerance = 5e-5;          // at the default level: a 32-bit phase drifts by about 2e-5 over these frames
const releaseFrames = 400 * blockSize; // longer than the default release of 250 ms
const leaseMilliseconds = 2000;  // src/juce-web/ScreenNotes.h
const controls = ['attack_ms', 'decay_ms', 'sustain', 'release_ms', 'level'];

function startHost() {
  const host = spawn(hostProgram, [title, patch], { stdio: ['pipe', 'pipe', 'inherit'] });
  const answers = createInterface({ input: host.stdout })[Symbol.asyncIterator]();
  after(() => host.kill());
  const ask = async message => {
    host.stdin.write(`${JSON.stringify(message)}\n`);
    const { value, done } = await answers.next();
    assert.equal(done, false, 'the host answered');
    return JSON.parse(value);
  };
  const listeners = new Map();
  let nextToken = 1;
  const backend = {
    getNativeFunction: name => (...args) => ask({ call: name, args }),
    addEventListener: (name, listener) => { listeners.set(nextToken, { name, listener }); return nextToken++; },
    removeEventListener: token => { listeners.delete(token); },
  };
  return {
    ask, bindings: createBindings(backend),
    play: frames => ask({ play: frames }),
    /** Moves the host's clock on and ticks its UI timer; each event it sends goes to the page's listeners. */
    async tick(milliseconds = 0) {
      const events = await ask({ clock: milliseconds });
      for (const { event, payload } of events)
        for (const entry of [...listeners.values()]) if (entry.name === event) entry.listener(payload);
      return events;
    },
  };
}

const loudest = samples => samples.reduce((peak, sample) => Math.max(peak, Math.abs(sample)), 0);
const codeOf = async promise => { try { await promise; } catch (error) { return error.code; } return 'no error'; };

/** Requires `samples` to be the note's sine at `level` from its first frame, rising in a straight line over the attack. */
function assertNoteFromItsStart(samples, note, level) {
  const hz = baseHz * 2 ** ((note - baseNote) / 12);
  samples.forEach((sample, frame) => {
    const expected = level * Math.min(1, frame / attackFrames) * Math.sin(2 * Math.PI * hz * frame / sampleRate);
    assert.ok(Math.abs(sample - expected) <= tolerance * level / defaultLevel, `note ${note}, frame ${frame} should be ${expected}, got ${sample}`);
  });
}

test('a note the page starts sounds as the patch plays it, and ends when the page ends it', async () => {
  const { bindings, play } = startHost();
  assert.equal(loudest(await play(blockSize * 10)), 0, 'the product is silent before a note');
  assert.deepEqual(await bindings.noteOn({ note: baseNote + 12, velocity: 0.8 }), {});
  assertNoteFromItsStart(await play(comparedFrames), baseNote + 12, defaultLevel);
  assert.deepEqual(await bindings.noteOff({ note: baseNote + 12 }), {});
  await play(releaseFrames);
  assert.ok(loudest(await play(blockSize * 10)) < 1e-4, 'the note ends after its release');
});

test('a note ends when the page stops answering, and a heartbeat keeps it', async () => {
  const { bindings, play, tick } = startHost();
  await bindings.noteOn({ note: baseNote, velocity: 0.8 });
  await tick(leaseMilliseconds - 1);
  assert.ok(loudest(await play(blockSize * 20)) > 0.02, 'the note sounds on while its lease lasts');
  assert.deepEqual(await bindings.noteHeartbeat(), {});
  await tick(leaseMilliseconds - 1);
  assert.ok(loudest(await play(blockSize * 20)) > 0.02, 'a heartbeat keeps it for another lease');
  await tick(1);
  await play(releaseFrames);
  assert.ok(loudest(await play(blockSize * 10)) < 1e-4, 'a page quiet for a whole lease loses its note');
});

test('the page reads the state and reads, sets and is told of the controls', async () => {
  const { bindings, play, tick } = startHost();
  assert.deepEqual(await bindings.getState(), { title, kind: 'instrument', ready: true, error: '' });

  const told = [];
  const stop = bindings.onControlChanged(change => told.push(change));
  await tick();
  assert.deepEqual(told.map(change => change.name), controls, 'at first the page is told of every control, in the patch\'s order');
  assert.deepEqual(told[4], { name: 'level', normalised: defaultLevel, value: defaultLevel, text: '0.250' });
  assert.deepEqual(await bindings.getControl({ name: 'level' }), { normalised: defaultLevel, value: defaultLevel, text: '0.250' });

  told.length = 0;
  assert.deepEqual(await bindings.setControl({ name: 'level', normalised: 1 }), { normalised: 1, value: 1, text: '1.000' });
  await tick();
  assert.deepEqual(told, [{ name: 'level', normalised: 1, value: 1, text: '1.000' }], 'the page is told what the control now is, once');
  await tick();
  assert.equal(told.length, 1);
  stop();

  await play(blockSize * 40); // longer than the 10 ms glide of a control
  await bindings.noteOn({ note: baseNote, velocity: 0.8 });
  assertNoteFromItsStart(await play(comparedFrames), baseNote, 1);
});

test('what the client refuses the host refuses too, and neither makes a sound', async () => {
  const { ask, bindings, play } = startHost();
  const refused = [
    ['noteOn', { note: 128, velocity: 0.8 }, errorCodes.outOfRange],
    ['noteOn', { note: baseNote, velocity: 0 }, errorCodes.outOfRange],
    ['noteOn', { note: baseNote }, errorCodes.missingArgument],
    ['noteOn', { note: 60.5, velocity: 0.8 }, errorCodes.wrongType],
    ['setControl', { name: 'level', normalised: 1.5 }, errorCodes.outOfRange],
    ['getControl', { name: 'x'.repeat(65) }, errorCodes.tooLong],
  ];
  for (const [call, values, code] of refused) {
    assert.equal(await codeOf(bindings[call](values)), code, `the client refuses ${call} ${JSON.stringify(values)}`);
    const fromHost = await ask({ call, args: [values] });
    assert.deepEqual([fromHost.ok, fromHost.error.code], [false, code], `the host refuses ${call} ${JSON.stringify(values)}`);
  }
  assert.equal(await codeOf(bindings.getControl({ name: 'cutoff' })), errorCodes.refused, 'a control the product does not have');
  assert.equal((await ask({ call: 'setSwing', args: [{}] })).error.code, errorCodes.unknownCall, 'a call nothing declares');
  assert.equal(loudest(await play(blockSize * 10)), 0);
  assert.deepEqual(await bindings.getControl({ name: 'level' }), { normalised: defaultLevel, value: defaultLevel, text: '0.250' });
});
