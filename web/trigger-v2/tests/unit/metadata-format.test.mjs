import assert from 'node:assert/strict';
import test from 'node:test';
import {
  formatEditableValue,
  formatParameterValue,
  formatTimingBadge,
  normalizedToPhysical,
  parseParameterInput,
  physicalToNormalized,
  stepNormalizedValue,
} from '../../src/engine/metadata-format.mjs';

test('formats float, int, bool, and enum purely from ParameterMetadata', () => {
  const gain = { id: 'a', name: 'Gain', minValue: -60, maxValue: 12, valueType: 'float', unit: 'dB', step: 0.5, updateTiming: 'realtime' };
  const norm0 = physicalToNormalized(gain, 0);
  assert.equal(formatParameterValue(gain, norm0), '0.0 dB');
  assert.equal(formatEditableValue(gain, norm0), '0.0');
  assert.equal(formatParameterValue(gain, 1), '+12.0 dB');
  assert.equal(parseParameterInput(gain, '-12 dB'), physicalToNormalized(gain, -12));
  assert.equal(parseParameterInput(gain, '999'), 1);
  assert.equal(parseParameterInput(gain, 'abc'), null);

  const voices = { id: 'b', name: 'Voices', minValue: 1, maxValue: 16, valueType: 'int', unit: '', updateTiming: 'noteOn' };
  assert.equal(normalizedToPhysical(voices, 0.5), 9);
  assert.equal(formatParameterValue(voices, 0.5), '9');
  assert.equal(parseParameterInput(voices, '5.7'), physicalToNormalized(voices, 6));
  assert.equal(formatTimingBadge(voices), 'Note-On');

  const bypass = { id: 'c', name: 'Bypass', minValue: 0, maxValue: 1, valueType: 'bool', unit: '', updateTiming: 'audioRate' };
  assert.equal(formatParameterValue(bypass, 0.8), 'On');
  assert.equal(parseParameterInput(bypass, 'on'), 1);
  assert.equal(parseParameterInput(bypass, 'false'), 0);
  assert.equal(formatTimingBadge(bypass), 'Audio-Rate');

  const mode = { id: 'd', name: 'Mode', minValue: 0, maxValue: 2, valueType: 'enum', enumValues: ['LP', 'BP', 'HP'], unit: '', updateTiming: 'structural' };
  assert.equal(formatParameterValue(mode, 0.5), 'BP');
  assert.equal(parseParameterInput(mode, 'bp'), 0.5);
  assert.equal(stepNormalizedValue(mode, 0, 1), 0.5);
  assert.equal(formatTimingBadge(mode), 'Rebuild');
});
