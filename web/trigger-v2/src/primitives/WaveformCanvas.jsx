import React, { useEffect, useRef, useState } from 'react';

function drawWaveformCanvas(canvas, container, { waveform, startFrame, playbackStartFrame, endFrame, loopEnabled }) {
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
  const loopTint = styles.getPropertyValue('--dd-mod-a').trim() || '#3FD0C9';
  const scrim = styles.getPropertyValue('--dd-scrim').trim() || 'rgba(19, 15, 12, 0.48)';

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = wellBg;
  ctx.fillRect(0, 0, width, height);

  const totalFrames = Number(waveform?.frameCount ?? 0) || 1;
  const trimStartX = Math.max(0, Math.min(1, startFrame / totalFrames)) * width;
  const startRatio = Math.max(0, Math.min(1, playbackStartFrame / totalFrames));
  const endRatio = Math.max(startRatio, Math.min(1, endFrame / totalFrames));
  const startX = startRatio * width;
  const endX = endRatio * width;

  // Active region tint & outer scrim
  ctx.fillStyle = loopEnabled ? 'rgba(63, 208, 201, 0.10)' : 'rgba(224, 138, 78, 0.08)';
  ctx.fillRect(startX, 0, Math.max(2, endX - startX), height);

  // Subtle horizontal guides (-inf zero crossing + +/- 50%)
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
    for (let i = 1; i < buckets.length; i += 1) {
      ctx.lineTo(xAt(i), yAt(buckets[i].max));
    }
    for (let i = buckets.length - 1; i >= 0; i -= 1) {
      ctx.lineTo(xAt(i), yAt(buckets[i].min));
    }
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
    for (let i = 1; i < buckets.length; i += 1) {
      ctx.lineTo(xAt(i), yAt(buckets[i].max));
    }
    ctx.moveTo(xAt(0), yAt(buckets[0].min));
    for (let i = 1; i < buckets.length; i += 1) {
      ctx.lineTo(xAt(i), yAt(buckets[i].min));
    }
    ctx.stroke();
  }

  // Dim outside active start..end bounds
  ctx.fillStyle = scrim;
  if (startX > 0) ctx.fillRect(0, 0, startX, height);
  if (endX < width) ctx.fillRect(endX, 0, width - endX, height);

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

  // Start / End vertical markers & flag triangles
  const markerColor = loopEnabled ? loopTint : accent;
  ctx.strokeStyle = markerColor;
  ctx.fillStyle = markerColor;
  ctx.lineWidth = 1.5;
  for (const [x, dir] of [
    [startX, 1],
    [endX, -1],
  ]) {
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, height);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x + dir * 7, 0);
    ctx.lineTo(x, 7);
    ctx.closePath();
    ctx.fill();
  }
}

export function WaveformCanvas({
  waveform,
  startFrame = 0,
  playbackStartFrame = startFrame,
  endFrame = 0,
  loopEnabled = false,
  onFileDrop,
}) {
  const [dragOver, setDragOver] = useState(false);
  const containerRef = useRef(null);
  const canvasRef = useRef(null);
  const inputRef = useRef(null);
  const buckets = waveform?.buckets ?? [];

  useEffect(() => {
    const container = containerRef.current;
    const canvas = canvasRef.current;
    if (!container || !canvas) return undefined;

    const redraw = () =>
      drawWaveformCanvas(canvas, container, { waveform, startFrame, playbackStartFrame, endFrame, loopEnabled });
    redraw();

    const observer = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(redraw) : null;
    observer?.observe(container);
    return () => observer?.disconnect();
  }, [waveform, startFrame, playbackStartFrame, endFrame, loopEnabled]);

  const handleDrop = (e) => {
    e.preventDefault();
    setDragOver(false);
    const file = e.dataTransfer?.files?.[0];
    if (file) onFileDrop?.(file);
  };

  return (
    <div
      ref={containerRef}
      className={`dd-waveform-drop ${dragOver ? 'is-drag-over' : ''}`}
      data-testid="waveform-dropzone"
      onDragOver={(e) => {
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
    >
      <canvas
        ref={canvasRef}
        className="dd-waveform-canvas"
        data-testid="waveform-canvas"
        data-buckets={buckets.length}
        data-start-frame={playbackStartFrame}
      />
      <input
        ref={inputRef}
        type="file"
        accept=".wav,audio/wav"
        className="dd-sr-only"
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) onFileDrop?.(file);
          e.target.value = '';
        }}
      />
      <button type="button" className="dd-waveform-hint" onClick={() => inputRef.current?.click()}>
        Drop WAV here or click to browse
      </button>
    </div>
  );
}
