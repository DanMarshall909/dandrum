import { expect, test } from '@playwright/test';

function makePcm16WavBuffer(frames = 4096) {
  const buf = Buffer.alloc(44 + frames * 2);
  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + frames * 2, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(48000, 24);
  buf.writeUInt32LE(96000, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(frames * 2, 40);
  for (let i = 0; i < frames; i += 1) {
    buf.writeInt16LE(i % 2 === 0 ? 12000 : -12000, 44 + i * 2);
  }
  return buf;
}

test('Simple Sampler walking skeleton edits parameters, inspects latency, auditions notes, and logs invalid file faults', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByTestId('simple-sampler-panel')).toBeVisible();
  const waveCanvas = page.getByTestId('waveform-canvas');
  await expect(waveCanvas).toBeVisible();
  await expect(waveCanvas).toHaveAttribute('data-buckets', '1024');
  const waveBox = await waveCanvas.boundingBox();
  expect(waveBox.width).toBeGreaterThan(200);
  expect(waveBox.height).toBeGreaterThan(80);

  // All three Bitwig-style control groups render side-by-side horizontally (Playback | Loop | Output)
  const playbackBox = await page.getByTestId('control-group-playback').boundingBox();
  const loopBox = await page.getByTestId('control-group-loop').boundingBox();
  const outputBox = await page.getByTestId('control-group-output').boundingBox();
  expect(Math.abs(playbackBox.y - loopBox.y)).toBeLessThan(10);
  expect(Math.abs(loopBox.y - outputBox.y)).toBeLessThan(10);
  expect(loopBox.x).toBeGreaterThan(playbackBox.x);
  expect(outputBox.x).toBeGreaterThan(loopBox.x);

  const gainKnob = page.getByRole('slider', { name: 'Gain' });
  const panKnob = page.getByRole('slider', { name: 'Pan' });
  const gainPos = await gainKnob.boundingBox();
  const panPos = await panKnob.boundingBox();
  expect(Math.abs(gainPos.y - panPos.y)).toBeLessThan(10);
  expect(panPos.x).toBeGreaterThan(gainPos.x);
  const initialGainText = await gainKnob.getAttribute('aria-valuetext');
  expect(initialGainText).toBe('0.0 dB');

  // Keyboard increment and Undo/Redo cycle
  await gainKnob.focus();
  await page.keyboard.press('ArrowUp');
  await expect(gainKnob).toHaveAttribute('aria-valuetext', '+0.5 dB');

  await page.getByTestId('undo-btn').click();
  await expect(gainKnob).toHaveAttribute('aria-valuetext', '0.0 dB');
  await page.getByTestId('redo-btn').click();
  await expect(gainKnob).toHaveAttribute('aria-valuetext', '+0.5 dB');

  // Start & End dials update live waveform markers and Undo restores them
  const startKnob = page.getByRole('slider', { name: 'Start', exact: true });
  const endKnob = page.getByRole('slider', { name: 'End', exact: true });
  await expect(waveCanvas).toHaveAttribute('data-start-frame', '0');
  await expect(waveCanvas).toHaveAttribute('data-end-frame', '24000');
  await startKnob.focus();
  await page.keyboard.press('ArrowUp');
  await expect(startKnob).toHaveAttribute('aria-valuetext', '1%');
  await expect(waveCanvas).not.toHaveAttribute('data-start-frame', '0');
  await endKnob.focus();
  await page.keyboard.press('ArrowDown');
  await expect(endKnob).toHaveAttribute('aria-valuetext', '99%');
  await expect(waveCanvas).not.toHaveAttribute('data-end-frame', '24000');
  await page.getByTestId('undo-btn').click();
  await expect(waveCanvas).toHaveAttribute('data-end-frame', '24000');

  // Loop mode segmented bar + Loop Start / Loop End / Fade dials update waveform attributes
  await expect(waveCanvas).toHaveAttribute('data-loop-mode', 'off');
  await page.getByTestId('loop-mode-forward').click();
  await expect(waveCanvas).toHaveAttribute('data-loop-mode', 'forward');
  const loopStartKnob = page.getByRole('slider', { name: 'Loop Start' });
  const loopEndKnob = page.getByRole('slider', { name: 'Loop End' });
  await loopStartKnob.focus();
  await page.keyboard.press('ArrowUp');
  await expect(loopStartKnob).toHaveAttribute('aria-valuetext', '1%');
  await expect(waveCanvas).not.toHaveAttribute('data-loop-start', '0');
  await loopEndKnob.focus();
  await page.keyboard.press('ArrowDown');
  await expect(loopEndKnob).toHaveAttribute('aria-valuetext', '99%');
  await expect(waveCanvas).not.toHaveAttribute('data-loop-end', '24000');
  await page.getByTestId('loop-mode-pingpong').click();
  await expect(waveCanvas).toHaveAttribute('data-loop-mode', 'ping_pong');

  // Direct canvas dragging updates Start, End, Loop End markers + synced dials + Undo
  const canvasBox = await waveCanvas.boundingBox();
  await page.mouse.move(canvasBox.x + 2, canvasBox.y + 10);
  await page.mouse.down();
  await page.mouse.move(canvasBox.x + canvasBox.width * 0.25, canvasBox.y + 10);
  await page.mouse.up();
  expect(Number(await waveCanvas.getAttribute('data-start-frame'))).toBeGreaterThan(2000);
  await expect(startKnob).not.toHaveAttribute('aria-valuetext', '0%');

  await page.mouse.move(canvasBox.x + canvasBox.width - 2, canvasBox.y + 10);
  await page.mouse.down();
  await page.mouse.move(canvasBox.x + canvasBox.width * 0.75, canvasBox.y + 10);
  await page.mouse.up();
  expect(Number(await waveCanvas.getAttribute('data-end-frame'))).toBeLessThan(22000);
  await expect(endKnob).not.toHaveAttribute('aria-valuetext', '100%');

  await page.getByTestId('undo-btn').click();
  await expect(waveCanvas).toHaveAttribute('data-end-frame', '24000');

  // Zero-X snap toggle and Fade In / Fade Out dials update waveform fade overlays and Undo
  const zeroBtn = page.getByTestId('zero-x-toggle');
  await expect(zeroBtn).toHaveAttribute('aria-pressed', 'false');
  await zeroBtn.click();
  await expect(zeroBtn).toHaveAttribute('aria-pressed', 'true');

  const fadeInKnob = page.getByRole('slider', { name: 'Fade In' });
  const fadeOutKnob = page.getByRole('slider', { name: 'Fade Out' });
  await fadeInKnob.focus();
  await page.keyboard.press('ArrowUp');
  await expect(waveCanvas).toHaveAttribute('data-fade-in-ms', '1');
  await fadeOutKnob.focus();
  await page.keyboard.press('ArrowUp');
  await expect(waveCanvas).toHaveAttribute('data-fade-out-ms', '1');
  await page.getByTestId('undo-btn').click();
  await expect(waveCanvas).toHaveAttribute('data-fade-out-ms', '0');

  // Typing a value inline commits clamped unit-tolerant numbers and Escape cancels
  await page.getByRole('button', { name: /^Fade In value/ }).click();
  const fadeInput = page.getByRole('textbox', { name: 'Edit Fade In' });
  await fadeInput.fill('120ms');
  await fadeInput.press('Enter');
  await expect(fadeInKnob).toHaveAttribute('aria-valuetext', '120 ms');
  await expect(waveCanvas).toHaveAttribute('data-fade-in-ms', '120');

  await page.getByRole('button', { name: /^Fade In value/ }).click();
  const fadeCancelInput = page.getByRole('textbox', { name: 'Edit Fade In' });
  await fadeCancelInput.fill('450');
  await fadeCancelInput.press('Escape');
  await expect(fadeInKnob).toHaveAttribute('aria-valuetext', '120 ms');

  // Pointer drag adjustment on Pitch knob
  const pitchKnob = page.getByRole('slider', { name: 'Pitch' });
  const box = await pitchKnob.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 - 40);
  await page.mouse.up();
  expect(await pitchKnob.getAttribute('aria-valuetext')).not.toBe('0.0 st');

  // Sampler owns zero IR UI; preview latency toggle lives inside the host Latency popover
  await expect(page.getByTestId('simple-sampler-panel').getByTestId('latency-sim-toggle')).toHaveCount(0);
  await page.getByTestId('latency-badge').click();
  await expect(page.getByTestId('latency-popover')).toContainText('Zero latency');
  await page.getByTestId('latency-sim-toggle').click();
  await expect(page.getByTestId('latency-badge')).toContainText('512 smp');
  await expect(page.getByTestId('latency-popover')).toContainText('conv_ir (convolution)');

  // Playbar pad + QWERTY keyboard audition
  await page.getByTestId('note-pad-60').dispatchEvent('pointerdown');
  await expect(page.getByTestId('note-pad-60')).toHaveClass(/is-active/);
  await page.getByTestId('note-pad-60').dispatchEvent('pointerup');

  await page.getByTestId('qwerty-toggle').click();
  await page.keyboard.down('KeyA');
  await expect(page.getByTestId('note-pad-60')).toHaveClass(/is-active/);
  await page.keyboard.up('KeyA');

  // Load valid custom WAV via file input
  const wavInput = page.locator('input[type="file"]').first();
  await wavInput.setInputFiles({
    name: 'kick-custom.wav',
    mimeType: 'audio/wav',
    buffer: makePcm16WavBuffer(),
  });
  await expect(page.getByTestId('simple-sampler-panel')).toContainText('kick-custom.wav');

  // Load invalid file and verify Fault Log records structured fault without breaking active sampler
  await wavInput.setInputFiles({
    name: 'broken.txt',
    mimeType: 'text/plain',
    buffer: Buffer.from('definitely not wav'),
  });
  await expect(page.getByTestId('fault-log-btn')).toContainText('Faults (1)');
  await page.getByTestId('fault-log-btn').click();
  await expect(page.getByTestId('fault-log-drawer')).toBeVisible();
  await expect(page.getByTestId('fault-entry')).toContainText('unsupportedAudioFile');
  await expect(page.getByTestId('simple-sampler-panel')).toContainText('kick-custom.wav');
});

test('Unknown module type falls back cleanly to Altitude 1 MetadataAutoPanel', async ({ page }) => {
  await page.goto('/?moduleType=custom_experimental_fx');
  await expect(page.getByTestId('metadata-auto-panel')).toBeVisible();
  await expect(page.getByTestId('metadata-auto-panel')).toContainText('Altitude 1');
  await expect(page.getByRole('slider', { name: 'Gain' })).toBeVisible();
});
