export function hitTestWaveformMarker(
  clientX,
  clientY,
  rect,
  { totalFrames, playbackStartFrame, endFrame, loopEnabled, loopStartFrame, loopEndFrame },
) {
  if (!rect || !(rect.width > 0) || !(totalFrames > 0)) return null;
  const relX = clientX - rect.left;
  const relY = clientY - rect.top;
  if (relX < -12 || relX > rect.width + 12 || relY < 0 || relY > rect.height) return null;

  const xFor = (frame) => Math.max(0, Math.min(1, frame / totalFrames)) * rect.width;
  const playbackHandles = [
    { id: 'start', x: xFor(playbackStartFrame) },
    { id: 'end', x: Math.max(xFor(playbackStartFrame), xFor(endFrame)) },
  ];
  const loopHandles = loopEnabled
    ? [
        { id: 'loopStart', x: xFor(loopStartFrame) },
        { id: 'loopEnd', x: Math.max(xFor(loopStartFrame), xFor(loopEndFrame)) },
      ]
    : [];

  const preferLoop = loopEnabled && relY >= rect.height * 0.5;
  const ordered = preferLoop
    ? [...loopHandles, ...playbackHandles]
    : [...playbackHandles, ...loopHandles];

  const tolerance = 12;
  let best = null;
  let bestDist = Infinity;
  for (const handle of ordered) {
    const dist = Math.abs(relX - handle.x);
    if (dist <= tolerance && dist < bestDist) {
      best = handle.id;
      bestDist = dist;
    }
  }
  return best;
}

function drawFlag(ctx, x, yBase, dirX, dirY, highlighted) {
  const height = ctx.canvas.height / (window.devicePixelRatio || 1);
  ctx.save();
  ctx.lineWidth = highlighted ? 2.5 : 1.5;
  ctx.beginPath();
  ctx.moveTo(x, 0);
  ctx.lineTo(x, height);
  ctx.stroke();

  const w = highlighted ? 12 : 10;
  const h = highlighted ? 14 : 12;
  ctx.beginPath();
  ctx.moveTo(x, yBase);
  ctx.lineTo(x + dirX * w, yBase);
  ctx.lineTo(x, yBase + dirY * h);
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

export function drawWaveformCanvas(
  canvas,
  container,
  {
    waveform,
    startFrame,
    playbackStartFrame,
    endFrame,
    loopEnabled,
    loopStartFrame,
    loopEndFrame,
    loopFade = 0,
    fadeInMs = 0,
    fadeOutMs = 0,
    hoveredHandle = null,
    activeHandle = null,
  },
) {
  const rect = container.getBoundingClientRect();
  const width = Math.max(1, Math.round(rect.width));
  const height = Math.max(1, Math.round(rect.height));
  const dpr = Math.min(3, window.devicePixelRatio || 1);
  if (canvas.width !== width * dpr || canvas.height !== height * dpr) {
    canvas.width = width * dpr;
    canvas.height = height * dpr;
  }
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  const styles = getComputedStyle(container);
  const wellBg = styles.getPropertyValue('--surface-well').trim() || '#130F0C';
  const lineColor = styles.getPropertyValue('--border-hairline').trim() || '#2F271F';
  const waveFill = styles.getPropertyValue('--color-waveform-region').trim() || '#E6D6BE';
  const accent = styles.getPropertyValue('--color-action').trim() || '#E08A4E';
  const accentHi = styles.getPropertyValue('--dd-vermilion-hi').trim() || '#EAA170';
  const loopTint = styles.getPropertyValue('--dd-mod-a').trim() || '#3FD0C9';
  const scrim = styles.getPropertyValue('--dd-scrim').trim() || 'rgba(19, 15, 12, 0.48)';

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = wellBg;
  ctx.fillRect(0, 0, width, height);

  const totalFrames = Number(waveform?.frameCount ?? 0) || 1;
  const xFor = (frame) => Math.max(0, Math.min(1, frame / totalFrames)) * width;
  const trimStartX = xFor(startFrame);
  const startX = xFor(playbackStartFrame);
  const endX = Math.max(startX, xFor(endFrame));
  const loopStartX = xFor(loopStartFrame);
  const loopEndX = Math.max(loopStartX, xFor(loopEndFrame));

  ctx.fillStyle = 'rgba(224, 138, 78, 0.08)';
  ctx.fillRect(startX, 0, Math.max(2, endX - startX), height);

  if (loopEnabled && loopEndX > loopStartX) {
    ctx.fillStyle = 'rgba(63, 208, 201, 0.14)';
    ctx.fillRect(loopStartX, 0, loopEndX - loopStartX, height);
  }

  const midY = height * 0.5;
  ctx.strokeStyle = lineColor;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, midY);
  ctx.lineTo(width, midY);
  ctx.moveTo(0, height * 0.25);
  ctx.lineTo(width, height * 0.25);
  ctx.moveTo(0, height * 0.75);
  ctx.lineTo(width, height * 0.75);
  ctx.stroke();

  const buckets = waveform?.buckets ?? [];
  if (buckets.length > 0) {
    const scaleY = midY - 10;
    const xAt = (i) => ((i + 0.5) / buckets.length) * width;
    const yAt = (amp) => midY - Math.max(-1, Math.min(1, amp)) * scaleY;

    ctx.beginPath();
    ctx.moveTo(xAt(0), yAt(buckets[0].max));
    for (let i = 1; i < buckets.length; i += 1) ctx.lineTo(xAt(i), yAt(buckets[i].max));
    for (let i = buckets.length - 1; i >= 0; i -= 1) ctx.lineTo(xAt(i), yAt(buckets[i].min));
    ctx.closePath();

    ctx.save();
    ctx.globalAlpha = 0.26;
    ctx.fillStyle = waveFill;
    ctx.fill();
    ctx.restore();

    ctx.strokeStyle = waveFill;
    ctx.lineWidth = 1.25;
    ctx.lineJoin = 'round';
    ctx.beginPath();
    ctx.moveTo(xAt(0), yAt(buckets[0].max));
    for (let i = 1; i < buckets.length; i += 1) ctx.lineTo(xAt(i), yAt(buckets[i].max));
    ctx.moveTo(xAt(0), yAt(buckets[0].min));
    for (let i = 1; i < buckets.length; i += 1) ctx.lineTo(xAt(i), yAt(buckets[i].min));
    ctx.stroke();
  }

  ctx.fillStyle = scrim;
  if (startX > 0) ctx.fillRect(0, 0, startX, height);
  if (endX < width) ctx.fillRect(endX, 0, width - endX, height);

  // Fade In / Fade Out envelopes (shaded gain attenuation + curve)
  const sampleRateHz = Number(waveform?.sampleRateHz ?? 48000) || 48000;
  const activeSpanPx = Math.max(0, endX - startX);
  const fadeInPx = Math.min(activeSpanPx * 0.5, ((fadeInMs / 1000) * sampleRateHz / totalFrames) * width);
  const fadeOutPx = Math.min(activeSpanPx * 0.5, ((fadeOutMs / 1000) * sampleRateHz / totalFrames) * width);

  if (fadeInPx > 1) {
    ctx.save();
    ctx.fillStyle = scrim;
    ctx.beginPath();
    ctx.moveTo(startX, 0);
    ctx.lineTo(startX + fadeInPx, 0);
    ctx.lineTo(startX, height);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = accent;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(startX, height);
    ctx.lineTo(startX + fadeInPx, 0);
    ctx.stroke();
    ctx.restore();
  }

  if (fadeOutPx > 1) {
    ctx.save();
    ctx.fillStyle = scrim;
    ctx.beginPath();
    ctx.moveTo(endX - fadeOutPx, 0);
    ctx.lineTo(endX, 0);
    ctx.lineTo(endX, height);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = accent;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(endX - fadeOutPx, 0);
    ctx.lineTo(endX, height);
    ctx.stroke();
    ctx.restore();
  }

  if (playbackStartFrame > startFrame && trimStartX > 0) {
    ctx.save();
    ctx.strokeStyle = lineColor;
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(trimStartX, 0);
    ctx.lineTo(trimStartX, height);
    ctx.stroke();
    ctx.restore();
  }

  const startHi = activeHandle === 'start' || hoveredHandle === 'start';
  const endHi = activeHandle === 'end' || hoveredHandle === 'end';
  ctx.strokeStyle = startHi ? accentHi : accent;
  ctx.fillStyle = startHi ? accentHi : accent;
  drawFlag(ctx, startX, 0, 1, 1, startHi);
  ctx.strokeStyle = endHi ? accentHi : accent;
  ctx.fillStyle = endHi ? accentHi : accent;
  drawFlag(ctx, endX, 0, -1, 1, endHi);

  if (loopEnabled) {
    const lsHi = activeHandle === 'loopStart' || hoveredHandle === 'loopStart';
    const leHi = activeHandle === 'loopEnd' || hoveredHandle === 'loopEnd';
    ctx.strokeStyle = loopTint;
    ctx.fillStyle = loopTint;
    drawFlag(ctx, loopStartX, height, 1, -1, lsHi);
    drawFlag(ctx, loopEndX, height, -1, -1, leHi);
    if (loopFade > 0.005) {
      const fadePx = Math.min((loopEndX - loopStartX) * 0.5, (loopEndX - loopStartX) * loopFade * 0.5);
      ctx.save();
      ctx.globalAlpha = 0.7;
      ctx.setLineDash([3, 3]);
      ctx.beginPath();
      ctx.moveTo(loopStartX, height);
      ctx.lineTo(loopStartX + fadePx, 0);
      ctx.moveTo(loopEndX - fadePx, 0);
      ctx.lineTo(loopEndX, height);
      ctx.stroke();
      ctx.restore();
    }
  }
}
