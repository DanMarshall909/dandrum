import React, { useRef } from 'react';
import { Button } from '../primitives/Button.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { WaveformCanvas } from '../primitives/WaveformCanvas.jsx';
import { BoundKnob } from '../registry/BoundKnob.jsx';
import { useActions, useParameter, usePatch } from '../state/hooks.mjs';

const LOOP_MODES = [
  { key: 'off', label: 'Off', norm: 0, testId: 'loop-mode-off' },
  { key: 'forward', label: 'Fwd', norm: 0.5, testId: 'loop-mode-forward' },
  { key: 'ping_pong', label: 'Ping-Pong', norm: 1, testId: 'loop-mode-pingpong' },
];

export function SimpleSamplerPanel() {
  const { sources, waveform } = usePatch();
  const startParam = useParameter('sampler.start_offset');
  const endParam = useParameter('sampler.end_offset');
  const fadeInParam = useParameter('sampler.fade_in_ms');
  const fadeOutParam = useParameter('sampler.fade_out_ms');
  const zeroSnapParam = useParameter('sampler.snap_zero_crossing');
  const loopModeParam = useParameter('sampler.loop_mode');
  const loopStartParam = useParameter('sampler.loop_start');
  const loopEndParam = useParameter('sampler.loop_end');
  const loopFadeParam = useParameter('sampler.loop_fade');
  const actions = useActions();
  const fileInputRef = useRef(null);

  const source = sources[0];
  const region = source?.regions?.[0];
  const totalFrames = Number(source?.frameCount ?? 0) || 1;
  const snapZeroEnabled = Boolean(zeroSnapParam.meta && zeroSnapParam.value >= 0.5);
  const rawStart = startParam.meta
    ? Math.min(Math.max(0, totalFrames - 2), Math.round(startParam.value * totalFrames))
    : Number(region?.startFrame ?? 0);
  const rawEnd = endParam.meta
    ? Math.max(rawStart + 1, Math.min(totalFrames, Math.round(endParam.value * totalFrames)))
    : Number(region?.endFrame ?? totalFrames);
  const startFrame = snapZeroEnabled ? actions.snapFrame(rawStart, 0, rawEnd - 1) : rawStart;
  const endFrame = snapZeroEnabled ? actions.snapFrame(rawEnd, startFrame + 1, totalFrames) : rawEnd;
  const spanFrames = Math.max(1, endFrame - startFrame);
  const rawLoopEnd = loopEndParam.meta
    ? Math.max(startFrame + 1, Math.min(endFrame, Math.round(startFrame + loopEndParam.value * spanFrames)))
    : Number(region?.loop?.endFrame ?? endFrame);
  const rawLoopStart = loopStartParam.meta
    ? Math.max(startFrame, Math.min(rawLoopEnd - 1, Math.round(startFrame + loopStartParam.value * spanFrames)))
    : Number(region?.loop?.startFrame ?? startFrame);
  const loopEndFrame = snapZeroEnabled ? actions.snapFrame(rawLoopEnd, startFrame + 1, endFrame) : rawLoopEnd;
  const loopStartFrame = snapZeroEnabled
    ? actions.snapFrame(rawLoopStart, startFrame, Math.max(startFrame, loopEndFrame - 1))
    : rawLoopStart;

  const loopModeIndex = loopModeParam.meta ? Math.round(loopModeParam.value * 2) : 0;
  const activeLoopMode = LOOP_MODES[loopModeIndex]?.key ?? region?.loop?.mode ?? 'off';
  const loopEnabled = activeLoopMode !== 'off';
  const fadeInMs = fadeInParam.meta ? fadeInParam.value * fadeInParam.meta.maxValue : Number(region?.fadeInMs ?? 0);
  const fadeOutMs = fadeOutParam.meta ? fadeOutParam.value * fadeOutParam.meta.maxValue : Number(region?.fadeOutMs ?? 0);
  const markerParams = { start: startParam, end: endParam, loopStart: loopStartParam, loopEnd: loopEndParam };

  const handleMarkerDrag = (handle, frame) => {
    if (handle === 'start') {
      const snapped = actions.snapFrame(frame, 0, Math.max(0, endFrame - 1));
      startParam.setValue(snapped / totalFrames);
    } else if (handle === 'end') {
      const snapped = actions.snapFrame(frame, startFrame + 1, totalFrames);
      endParam.setValue(snapped / totalFrames);
    } else if (handle === 'loopStart') {
      const snapped = actions.snapFrame(frame, startFrame, Math.max(startFrame, loopEndFrame - 1));
      loopStartParam.setValue((snapped - startFrame) / spanFrames);
    } else if (handle === 'loopEnd') {
      const snapped = actions.snapFrame(frame, Math.min(endFrame, loopStartFrame + 1), endFrame);
      loopEndParam.setValue((snapped - startFrame) / spanFrames);
    }
  };

  return (
    <section className="dd-panel dd-sampler-panel" data-testid="simple-sampler-panel">
      <header className="dd-panel-header">
        <div>
          <h1 className="dd-panel-title">Simple Sampler</h1>
          <p className="dd-panel-subtitle">
            {source?.name ?? source?.id ?? 'No sample loaded'} · {source?.sampleRateHz ?? 48000} Hz ·{' '}
            {startFrame}–{endFrame} / {totalFrames} frames
          </p>
        </div>
        <div className="dd-panel-actions">
          <StatusBadge tone="neutral">Altitude 2</StatusBadge>
          <input
            ref={fileInputRef}
            type="file"
            accept=".wav,audio/wav"
            className="dd-sr-only"
            onChange={(e) => {
              const file = e.target.files?.[0];
              if (file) actions.loadSampleFile(file);
              e.target.value = '';
            }}
          />
          <Button size="sm" variant="primary" onClick={() => fileInputRef.current?.click()} data-testid="load-wav-btn">
            Load WAV
          </Button>
        </div>
      </header>

      <WaveformCanvas
        waveform={waveform}
        startFrame={startFrame}
        playbackStartFrame={startFrame}
        endFrame={endFrame}
        loopMode={activeLoopMode}
        loopEnabled={loopEnabled}
        loopStartFrame={loopStartFrame}
        loopEndFrame={loopEndFrame}
        loopFade={loopFadeParam.meta ? loopFadeParam.value : 0}
        fadeInMs={fadeInMs}
        fadeOutMs={fadeOutMs}
        onMarkerDragStart={(handle) => markerParams[handle]?.beginGesture?.()}
        onMarkerDrag={handleMarkerDrag}
        onMarkerDragEnd={(handle) => markerParams[handle]?.endGesture?.()}
        onFileDrop={actions.loadSampleFile}
      />

      <div className="dd-control-groups">
        <section className="dd-control-group" data-testid="control-group-playback">
          <div className="dd-control-group-head">
            <h2 className="dd-control-group-title">Playback</h2>
            <button
              type="button"
              data-testid="zero-x-toggle"
              aria-pressed={snapZeroEnabled}
              title="Snap Start/End and Loop handles to nearest zero-crossing"
              className={`dd-segmented-btn dd-snap-btn ${snapZeroEnabled ? 'is-active' : ''}`}
              onClick={() => zeroSnapParam.setValue(snapZeroEnabled ? 0 : 1)}
            >
              Zero-X
            </button>
          </div>
          <div className="dd-control-group-row">
            <BoundKnob parameterId="sampler.start_offset" />
            <BoundKnob parameterId="sampler.end_offset" />
            <BoundKnob parameterId="sampler.fade_in_ms" />
            <BoundKnob parameterId="sampler.fade_out_ms" />
            <BoundKnob parameterId="sampler.pitch_semitones" />
          </div>
        </section>

        <section className="dd-control-group" data-testid="control-group-loop">
          <div className="dd-control-group-head">
            <h2 className="dd-control-group-title">Loop</h2>
            <div className="dd-segmented" role="group" aria-label="Loop mode">
              {LOOP_MODES.map((mode) => (
                <button
                  key={mode.key}
                  type="button"
                  data-testid={mode.testId}
                  aria-pressed={activeLoopMode === mode.key}
                  className={`dd-segmented-btn ${activeLoopMode === mode.key ? 'is-active' : ''}`}
                  onClick={() => loopModeParam.setValue(mode.norm)}
                >
                  {mode.label}
                </button>
              ))}
            </div>
          </div>
          <div className="dd-control-group-row">
            <BoundKnob parameterId="sampler.loop_start" tone="loop" dimmed={!loopEnabled} />
            <BoundKnob parameterId="sampler.loop_end" tone="loop" dimmed={!loopEnabled} />
            <BoundKnob parameterId="sampler.loop_fade" tone="loop" dimmed={!loopEnabled} />
          </div>
        </section>

        <section className="dd-control-group" data-testid="control-group-output">
          <h2 className="dd-control-group-title">Output</h2>
          <div className="dd-control-group-row">
            <BoundKnob parameterId="sampler.level" />
            <BoundKnob parameterId="sampler.pan" />
          </div>
        </section>
      </div>
    </section>
  );
}
