import React, { useRef } from 'react';
import { Button } from '../primitives/Button.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { Toggle } from '../primitives/Toggle.jsx';
import { WaveformCanvas } from '../primitives/WaveformCanvas.jsx';
import { BoundKnob } from '../registry/BoundKnob.jsx';
import { useActions, useParameter, usePatch, useTelemetry } from '../state/hooks.mjs';

const LOOP_MODES = [
  { key: 'off', label: 'Off', norm: 0, testId: 'loop-mode-off' },
  { key: 'forward', label: 'Fwd', norm: 0.5, testId: 'loop-mode-forward' },
  { key: 'ping_pong', label: 'Ping-Pong', norm: 1, testId: 'loop-mode-pingpong' },
];

export function SimpleSamplerPanel() {
  const { sources, waveform } = usePatch();
  const startParam = useParameter('sampler.start_offset');
  const endParam = useParameter('sampler.end_offset');
  const loopModeParam = useParameter('sampler.loop_mode');
  const loopStartParam = useParameter('sampler.loop_start');
  const loopEndParam = useParameter('sampler.loop_end');
  const loopFadeParam = useParameter('sampler.loop_fade');
  const telemetry = useTelemetry();
  const actions = useActions();
  const fileInputRef = useRef(null);

  const source = sources[0];
  const region = source?.regions?.[0];
  const totalFrames = Number(source?.frameCount ?? 0) || 1;
  const baseStart = Number(region?.startFrame ?? 0);
  const baseEnd = Number(region?.endFrame ?? totalFrames);
  const startFrame = startParam.meta
    ? Math.min(Math.max(0, totalFrames - 2), Math.round(startParam.value * totalFrames))
    : baseStart;
  const endFrame = endParam.meta
    ? Math.max(startFrame + 1, Math.min(totalFrames, Math.round(endParam.value * totalFrames)))
    : baseEnd;
  const spanFrames = Math.max(1, endFrame - startFrame);
  const loopEndFrame = loopEndParam.meta
    ? Math.max(startFrame + 1, Math.min(endFrame, Math.round(startFrame + loopEndParam.value * spanFrames)))
    : Number(region?.loop?.endFrame ?? endFrame);
  const loopStartFrame = loopStartParam.meta
    ? Math.max(startFrame, Math.min(loopEndFrame - 1, Math.round(startFrame + loopStartParam.value * spanFrames)))
    : Number(region?.loop?.startFrame ?? startFrame);

  const loopModeIndex = loopModeParam.meta ? Math.round(loopModeParam.value * 2) : 0;
  const activeLoopMode = LOOP_MODES[loopModeIndex]?.key ?? region?.loop?.mode ?? 'off';
  const loopEnabled = activeLoopMode !== 'off';
  const latencySimulated = (telemetry.latency?.totalSamples ?? 0) > 0;

  const markerParams = {
    start: startParam,
    end: endParam,
    loopStart: loopStartParam,
    loopEnd: loopEndParam,
  };

  const handleMarkerDragStart = (handle) => {
    markerParams[handle]?.beginGesture?.();
  };

  const handleMarkerDrag = (handle, frame) => {
    if (handle === 'start') {
      const clamped = Math.max(0, Math.min(endFrame - 1, frame));
      startParam.setValue(clamped / totalFrames);
    } else if (handle === 'end') {
      const clamped = Math.max(startFrame + 1, Math.min(totalFrames, frame));
      endParam.setValue(clamped / totalFrames);
    } else if (handle === 'loopStart') {
      const clamped = Math.max(startFrame, Math.min(loopEndFrame - 1, frame));
      loopStartParam.setValue((clamped - startFrame) / spanFrames);
    } else if (handle === 'loopEnd') {
      const clamped = Math.max(loopStartFrame + 1, Math.min(endFrame, frame));
      loopEndParam.setValue((clamped - startFrame) / spanFrames);
    }
  };

  const handleMarkerDragEnd = (handle) => {
    markerParams[handle]?.endGesture?.();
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
          <Toggle
            label="IR Latency"
            checked={latencySimulated}
            onChange={(checked) => actions.toggleLatencySimulation(checked)}
            data-testid="latency-sim-toggle"
          />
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
        onMarkerDragStart={handleMarkerDragStart}
        onMarkerDrag={handleMarkerDrag}
        onMarkerDragEnd={handleMarkerDragEnd}
        onFileDrop={actions.loadSampleFile}
      />

      <div className="dd-control-groups">
        <section className="dd-control-group" data-testid="control-group-playback">
          <h2 className="dd-control-group-title">Playback</h2>
          <div className="dd-control-group-row">
            <BoundKnob parameterId="sampler.start_offset" />
            <BoundKnob parameterId="sampler.end_offset" />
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
