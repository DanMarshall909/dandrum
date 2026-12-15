import React, { useEffect, useRef, useState } from 'react';
import { drawWaveformCanvas, hitTestWaveformMarker } from './draw-waveform.mjs';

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
  fadeInMs = 0,
  fadeOutMs = 0,
  onMarkerDragStart,
  onMarkerDrag,
  onMarkerDragEnd,
  onFileDrop,
}) {
  const [dragOver, setDragOver] = useState(false);
  const [hoveredHandle, setHoveredHandle] = useState(null);
  const [activeHandle, setActiveHandle] = useState(null);
  const dragHandleRef = useRef(null);
  const containerRef = useRef(null);
  const canvasRef = useRef(null);
  const inputRef = useRef(null);
  const buckets = waveform?.buckets ?? [];
  const totalFrames = Number(waveform?.frameCount ?? 0) || 1;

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
        fadeInMs,
        fadeOutMs,
        hoveredHandle,
        activeHandle,
      });
    redraw();

    const observer = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(redraw) : null;
    observer?.observe(container);
    return () => observer?.disconnect();
  }, [
    waveform,
    startFrame,
    playbackStartFrame,
    endFrame,
    loopEnabled,
    loopStartFrame,
    loopEndFrame,
    loopFade,
    fadeInMs,
    fadeOutMs,
    hoveredHandle,
    activeHandle,
  ]);

  const hitParams = {
    totalFrames,
    playbackStartFrame,
    endFrame,
    loopEnabled,
    loopStartFrame,
    loopEndFrame,
  };

  const handlePointerDown = (e) => {
    if (e.button !== 0 || !canvasRef.current) return;
    const rect = canvasRef.current.getBoundingClientRect();
    const handle = hitTestWaveformMarker(e.clientX, e.clientY, rect, hitParams);
    if (!handle) return;
    e.preventDefault();
    canvasRef.current.setPointerCapture?.(e.pointerId);
    dragHandleRef.current = handle;
    setActiveHandle(handle);
    onMarkerDragStart?.(handle);
  };

  const handlePointerMove = (e) => {
    if (!canvasRef.current) return;
    const rect = canvasRef.current.getBoundingClientRect();
    if (!dragHandleRef.current) {
      setHoveredHandle(hitTestWaveformMarker(e.clientX, e.clientY, rect, hitParams));
      return;
    }
    const ratio = rect.width > 0 ? Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)) : 0;
    onMarkerDrag?.(dragHandleRef.current, Math.round(ratio * totalFrames));
  };

  const finishDrag = () => {
    const handle = dragHandleRef.current;
    if (!handle) return;
    dragHandleRef.current = null;
    setActiveHandle(null);
    onMarkerDragEnd?.(handle);
  };

  const handleDrop = (e) => {
    e.preventDefault();
    setDragOver(false);
    if (!onFileDrop) return;
    const file = e.dataTransfer?.files?.[0];
    if (file) onFileDrop(file);
  };

  return (
    <div
      ref={containerRef}
      className={`dd-waveform-drop ${dragOver ? 'is-drag-over' : ''}`}
      data-testid="waveform-dropzone"
      onDragOver={(e) => {
        if (!onFileDrop) return;
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
    >
      <canvas
        ref={canvasRef}
        className="dd-waveform-canvas"
        style={{ cursor: activeHandle || hoveredHandle ? 'ew-resize' : 'default' }}
        data-testid="waveform-canvas"
        data-buckets={buckets.length}
        data-start-frame={playbackStartFrame}
        data-end-frame={endFrame}
        data-loop-mode={loopEnabled ? loopMode : 'off'}
        data-loop-start={loopStartFrame}
        data-loop-end={loopEndFrame}
        data-fade-in-ms={Math.round(fadeInMs)}
        data-fade-out-ms={Math.round(fadeOutMs)}
        data-active-handle={activeHandle ?? ''}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={finishDrag}
        onPointerCancel={finishDrag}
        onPointerLeave={() => !dragHandleRef.current && setHoveredHandle(null)}
      />
      {onFileDrop && (
        <>
          <input
            ref={inputRef}
            type="file"
            accept=".wav,audio/wav"
            className="dd-sr-only"
            onChange={(e) => {
              const file = e.target.files?.[0];
              if (file) onFileDrop(file);
              e.target.value = '';
            }}
          />
          <button type="button" className="dd-waveform-hint" onClick={() => inputRef.current?.click()}>
            Drop WAV here or click to browse
          </button>
        </>
      )}
    </div>
  );
}
