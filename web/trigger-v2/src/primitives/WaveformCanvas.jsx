import React, { useEffect, useRef, useState } from 'react';
import { drawWaveformCanvas } from './draw-waveform.mjs';

export function WaveformCanvas({
  waveform,
  startFrame = 0,
  playbackStartFrame = startFrame,
  endFrame = 0,
  loopMode = 'off',
  loopEnabled = loopMode !== 'off',
  loopStartFrame = startFrame,
  loopEndFrame = endFrame,
  loopFade = 0,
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
      drawWaveformCanvas(canvas, container, {
        waveform,
        startFrame,
        playbackStartFrame,
        endFrame,
        loopEnabled,
        loopStartFrame,
        loopEndFrame,
        loopFade,
      });
    redraw();

    const observer = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(redraw) : null;
    observer?.observe(container);
    return () => observer?.disconnect();
  }, [waveform, startFrame, playbackStartFrame, endFrame, loopEnabled, loopStartFrame, loopEndFrame, loopFade]);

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
        data-end-frame={endFrame}
        data-loop-mode={loopEnabled ? loopMode : 'off'}
        data-loop-start={loopStartFrame}
        data-loop-end={loopEndFrame}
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
