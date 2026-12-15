import assert from 'node:assert/strict';
import test from 'node:test';
import { hitTestWaveformMarker } from '../../src/primitives/draw-waveform.mjs';

test('hitTestWaveformMarker separates overlapping Start/LoopStart and End/LoopEnd handles by top/bottom half', () => {
  const rect = { left: 100, top: 200, width: 1000, height: 180 };
  const state = {
    totalFrames: 24000,
    playbackStartFrame: 0,
    endFrame: 24000,
    loopEnabled: true,
    loopStartFrame: 0,
    loopEndFrame: 24000,
  };

  assert.equal(hitTestWaveformMarker(102, 210, rect, state), 'start');
  assert.equal(hitTestWaveformMarker(102, 370, rect, state), 'loopStart');
  assert.equal(hitTestWaveformMarker(1098, 210, rect, state), 'end');
  assert.equal(hitTestWaveformMarker(1098, 370, rect, state), 'loopEnd');
  assert.equal(hitTestWaveformMarker(600, 290, rect, state), null);
});
