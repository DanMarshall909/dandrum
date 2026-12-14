import React, { useRef, useState } from 'react';

export function WaveformCanvas({
  waveform,
  startFrame = 0,
  endFrame = 0,
  loopEnabled = false,
  onFileDrop,
}) {
  const [dragOver, setDragOver] = useState(false);
  const inputRef = useRef(null);

  const totalFrames = Number(waveform?.frameCount ?? 0) || 1;
  const buckets = waveform?.buckets ?? [];
  const startPct = Math.max(0, Math.min(100, (startFrame / totalFrames) * 100));
  const endPct = Math.max(startPct, Math.min(100, (endFrame / totalFrames) * 100));

  const handleDrop = (e) => {
    e.preventDefault();
    setDragOver(false);
    const file = e.dataTransfer?.files?.[0];
    if (file) onFileDrop?.(file);
  };

  return (
    <div
      className={`dd-waveform-drop ${dragOver ? 'is-drag-over' : ''}`}
      data-testid="waveform-dropzone"
      onDragOver={(e) => {
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
    >
      <svg viewBox="0 0 1000 180" preserveAspectRatio="none" className="dd-waveform-svg">
        <rect
          x={startPct * 10}
          y="0"
          width={Math.max(4, (endPct - startPct) * 10)}
          height="180"
          className={loopEnabled ? 'dd-waveform-region is-loop' : 'dd-waveform-region'}
        />
        <line x1="0" y1="90" x2="1000" y2="90" className="dd-waveform-zero" />
        {buckets.map((bucket, idx) => {
          const x = (idx / Math.max(1, buckets.length)) * 1000;
          const w = Math.max(1, 1000 / Math.max(1, buckets.length) - 0.5);
          const yTop = 90 - Math.max(-1, Math.min(1, bucket.max)) * 84;
          const yBot = 90 - Math.max(-1, Math.min(1, bucket.min)) * 84;
          return (
            <rect
              key={idx}
              x={x}
              y={Math.min(yTop, yBot)}
              width={w}
              height={Math.max(2, Math.abs(yBot - yTop))}
              className="dd-waveform-bar"
            />
          );
        })}
        <line x1={startPct * 10} y1="0" x2={startPct * 10} y2="180" className="dd-waveform-marker" />
        <line x1={endPct * 10} y1="0" x2={endPct * 10} y2="180" className="dd-waveform-marker" />
      </svg>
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
