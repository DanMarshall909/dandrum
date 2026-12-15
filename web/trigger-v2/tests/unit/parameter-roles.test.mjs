import assert from 'node:assert/strict';
import test from 'node:test';
import { resolvePlaybarPads, resolveSamplerParameterIds } from '../../src/state/parameter-roles.mjs';

test('resolveSamplerParameterIds maps preview sampler.* roles with no leftovers', () => {
  const params = [
    { id: 'sampler.start_offset', name: 'Start' },
    { id: 'sampler.end_offset', name: 'End' },
    { id: 'sampler.fade_in_ms', name: 'Fade In' },
    { id: 'sampler.fade_out_ms', name: 'Fade Out' },
    { id: 'sampler.snap_zero_crossing', name: 'Zero-X' },
    { id: 'sampler.pitch_semitones', name: 'Pitch' },
    { id: 'sampler.loop_mode', name: 'Loop Mode' },
    { id: 'sampler.loop_start', name: 'Loop Start' },
    { id: 'sampler.loop_end', name: 'Loop End' },
    { id: 'sampler.loop_fade', name: 'Loop Fade' },
    { id: 'sampler.level', name: 'Gain' },
    { id: 'sampler.pan', name: 'Pan' },
  ];
  const { roles, extraParameters } = resolveSamplerParameterIds(params);
  assert.deepEqual(roles, {
    start: 'sampler.start_offset',
    end: 'sampler.end_offset',
    fadeIn: 'sampler.fade_in_ms',
    fadeOut: 'sampler.fade_out_ms',
    zeroSnap: 'sampler.snap_zero_crossing',
    pitch: 'sampler.pitch_semitones',
    loopMode: 'sampler.loop_mode',
    loopStart: 'sampler.loop_start',
    loopEnd: 'sampler.loop_end',
    loopFade: 'sampler.loop_fade',
    level: 'sampler.level',
    pan: 'sampler.pan',
  });
  assert.deepEqual(extraParameters, []);
});

test('resolveSamplerParameterIds prefers 2-segment root plugin IDs and isolates remaining host params', () => {
  const params = [
    { id: 'drums.pitch_ratio', name: 'Pitch' },
    { id: 'drums.start_offset', name: 'Start' },
    { id: 'drums.level', name: 'Level' },
    { id: 'drums.pan', name: 'Pan' },
    { id: 'drums.variation', name: 'Variation' },
    { id: 'drums.kick.pitch_ratio', name: 'Kick Pitch' },
    { id: 'drums.kick.level', name: 'Kick Level' },
    { id: 'drums.snare.level', name: 'Snare Level' },
  ];
  const { roles, extraParameters } = resolveSamplerParameterIds(params);
  assert.equal(roles.start, 'drums.start_offset');
  assert.equal(roles.pitch, 'drums.pitch_ratio');
  assert.equal(roles.level, 'drums.level');
  assert.equal(roles.pan, 'drums.pan');
  assert.equal(roles.loopMode, null);
  assert.equal(roles.zeroSnap, null);
  assert.deepEqual(
    extraParameters.map((p) => p.id),
    ['drums.variation', 'drums.kick.pitch_ratio', 'drums.kick.level', 'drums.snare.level'],
  );
});

test('resolvePlaybarPads returns chromatic C3..C4 for wide zones and discrete drum pads for kit zones', () => {
  const chromatic = resolvePlaybarPads({
    maps: [{ zones: [{ id: 'main', keyLow: 0, keyHigh: 127 }] }],
  });
  assert.equal(chromatic.length, 8);
  assert.equal(chromatic[0].note, 60);

  const empty = resolvePlaybarPads(null);
  assert.equal(empty.length, 8);
  assert.equal(empty[0].note, 60);

  const kit = resolvePlaybarPads({
    maps: [{
      zones: [
        { id: 'kick', keyLow: 36, keyHigh: 36 },
        { id: 'snare_soft', keyLow: 38, keyHigh: 38 },
        { id: 'snare_hard', keyLow: 38, keyHigh: 38 },
        { id: 'hat_closed', keyLow: 42, keyHigh: 42 },
        { id: 'hat_open', keyLow: 46, keyHigh: 46 },
      ],
    }],
  });
  assert.deepEqual(
    kit.map((p) => ({ note: p.note, label: p.label, keyHint: p.keyHint })),
    [
      { note: 36, label: 'kick (36)', keyHint: 'A' },
      { note: 38, label: 'snare (38)', keyHint: 'S' },
      { note: 42, label: 'hat closed (42)', keyHint: 'D' },
      { note: 46, label: 'hat open (46)', keyHint: 'F' },
    ],
  );
});
