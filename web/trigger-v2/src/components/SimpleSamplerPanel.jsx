import React, { useRef } from 'react';
import { Button } from '../primitives/Button.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { WaveformCanvas } from '../primitives/WaveformCanvas.jsx';
import { BoundKnob } from '../registry/BoundKnob.jsx';
import { MetadataAutoPanel } from '../registry/MetadataAutoPanel.jsx';
import { useActions, useParameter, usePatch } from '../state/hooks.mjs';

const LOOP_MODES = [
  { key: 'off', label: 'Off', norm: 0, testId: 'loop-mode-off' },
  { key: 'forward', label: 'Fwd', norm: 0.5, testId: 'loop-mode-forward' },
  { key: 'ping_pong', label: 'Ping-Pong', norm: 1, testId: 'loop-mode-pingpong' },
];

export function SimpleSamplerPanel() {
  const { mode, sources, waveform, samplerRoles, extraParameters } = usePatch();
  const canLoadFile = mode === 'preview';
  const startParam = useParameter(samplerRoles.start);
  const endParam = useParameter(samplerRoles.end);
  const fadeInParam = useParameter(samplerRoles.fadeIn);
  const fadeOutParam = useParameter(samplerRoles.fadeOut);
  const zeroSnapParam = useParameter(samplerRoles.zeroSnap);
  const loopModeParam = useParameter(samplerRoles.loopMode);
  const loopStartParam = useParameter(samplerRoles.loopStart);
  const loopEndParam = useParameter(samplerRoles.loopEnd);
  const loopFadeParam = useParameter(samplerRoles.loopFade);
  const hasLoopControls = Boolean(
    samplerRoles.loopMode || samplerRoles.loopStart || samplerRoles.loopEnd || samplerRoles.loopFade,
  );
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
          {canLoadFile && (
            <>
              <input ref={fileInputRef} type="file" accept=".wav,audio/wav" className="dd-sr-only" onChange={(e) => {
                if (e.target.files?.[0]) actions.loadSampleFile(e.target.files[0]);
                e.target.value = '';
              }} />
              <Button size="sm" variant="primary" onClick={() => fileInputRef.current?.click()} data-testid="load-wav-btn">
                Load WAV
              </Button>
            </>
          )}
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
        onFileDrop={canLoadFile ? actions.loadSampleFile : undefined}
      />

      <div className="dd-control-groups">
        <section className="dd-control-group" data-testid="control-group-playback">
          <div className="dd-control-group-head">
            <h2 className="dd-control-group-title">Playback</h2>
            {samplerRoles.zeroSnap && (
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
            )}
          </div>
          <div className="dd-control-group-row">
            <BoundKnob parameterId={samplerRoles.start} />
            <BoundKnob parameterId={samplerRoles.end} />
            <BoundKnob parameterId={samplerRoles.fadeIn} />
            <BoundKnob parameterId={samplerRoles.fadeOut} />
            <BoundKnob parameterId={samplerRoles.pitch} />
          </div>
        </section>

        {hasLoopControls && (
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
              <BoundKnob parameterId={samplerRoles.loopStart} tone="loop" dimmed={!loopEnabled} />
              <BoundKnob parameterId={samplerRoles.loopEnd} tone="loop" dimmed={!loopEnabled} />
              <BoundKnob parameterId={samplerRoles.loopFade} tone="loop" dimmed={!loopEnabled} />
            </div>
          </section>
        )}

        <section className="dd-control-group" data-testid="control-group-output">
          <h2 className="dd-control-group-title">Output</h2>
          <div className="dd-control-group-row">
            <BoundKnob parameterId={samplerRoles.level} />
            <BoundKnob parameterId={samplerRoles.pan} />
          </div>
        </section>
      </div>

      {extraParameters.length > 0 && (
        <details className="dd-host-params" data-testid="host-extra-parameters">
          <summary>Host Parameters ({extraParameters.length})</summary>
          <MetadataAutoPanel parameters={extraParameters} moduleType="host" />
        </details>
      )}
    </section>
  );
}
