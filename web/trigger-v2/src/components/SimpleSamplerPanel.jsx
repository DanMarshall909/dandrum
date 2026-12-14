import React, { useRef } from 'react';
import { Button } from '../primitives/Button.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { Toggle } from '../primitives/Toggle.jsx';
import { WaveformCanvas } from '../primitives/WaveformCanvas.jsx';
import { BoundKnob } from '../registry/BoundKnob.jsx';
import { useActions, useParameter, usePatch, useTelemetry } from '../state/hooks.mjs';

export function SimpleSamplerPanel() {
  const { parameters, sources, waveform } = usePatch();
  const startOffsetParam = useParameter('sampler.start_offset');
  const telemetry = useTelemetry();
  const actions = useActions();
  const fileInputRef = useRef(null);

  const source = sources[0];
  const region = source?.regions?.[0];
  const totalFrames = Number(source?.frameCount ?? 0);
  const startFrame = Number(region?.startFrame ?? 0);
  const endFrame = Number(region?.endFrame ?? totalFrames);
  const spanFrames = Math.max(0, endFrame - startFrame);
  const effectiveStartFrame = Math.min(
    Math.max(startFrame, endFrame - 1),
    Math.round(startFrame + (startOffsetParam?.value ?? 0) * spanFrames),
  );
  const loopEnabled = Boolean(region?.loop && region.loop.mode !== 'off');
  const loopStartFrame = Number(region?.loop?.startFrame ?? startFrame);
  const loopEndFrame = Number(region?.loop?.endFrame ?? endFrame);
  const latencySimulated = (telemetry.latency?.totalSamples ?? 0) > 0;

  const isOutputParam = (param) =>
    param.unit === 'dB' || param.id.endsWith('.level') || param.id.endsWith('.pan');
  const outputParams = parameters.filter(isOutputParam);
  const playbackParams = parameters.filter((param) => !isOutputParam(param));
  const groups = [
    { id: 'output', title: 'Output', params: outputParams },
    { id: 'playback', title: 'Playback', params: playbackParams },
  ].filter((group) => group.params.length > 0);

  return (
    <section className="dd-panel dd-sampler-panel" data-testid="simple-sampler-panel">
      <header className="dd-panel-header">
        <div>
          <h1 className="dd-panel-title">Simple Sampler</h1>
          <p className="dd-panel-subtitle">
            {source?.name ?? source?.id ?? 'No sample loaded'} · {source?.sampleRateHz ?? 48000} Hz · {totalFrames} frames · play from frame {effectiveStartFrame}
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
        playbackStartFrame={effectiveStartFrame}
        endFrame={endFrame}
        loopEnabled={loopEnabled}
        loopStartFrame={loopStartFrame}
        loopEndFrame={loopEndFrame}
        onFileDrop={actions.loadSampleFile}
      />

      <div className="dd-region-bar">
        <label className="dd-field">
          <span>Start frame</span>
          <input
            type="number"
            min={0}
            max={Math.max(0, endFrame - 1)}
            value={startFrame}
            onChange={(e) => actions.updateRegion({ startFrame: Number(e.target.value) })}
            data-testid="region-start-input"
          />
        </label>
        <label className="dd-field">
          <span>End frame</span>
          <input
            type="number"
            min={startFrame + 1}
            max={totalFrames}
            value={endFrame}
            onChange={(e) => actions.updateRegion({ endFrame: Number(e.target.value) })}
            data-testid="region-end-input"
          />
        </label>
        <Toggle
          label="Loop"
          checked={loopEnabled}
          onChange={(checked) => actions.updateRegion({ loopEnabled: checked })}
          data-testid="loop-toggle"
        />
        <label className="dd-field">
          <span>Loop start</span>
          <input
            type="number"
            min={startFrame}
            max={Math.max(startFrame, loopEndFrame - 1)}
            value={loopStartFrame}
            disabled={!loopEnabled}
            onChange={(e) => actions.updateRegion({ loopStartFrame: Number(e.target.value) })}
            data-testid="loop-start-input"
          />
        </label>
        <label className="dd-field">
          <span>Loop end</span>
          <input
            type="number"
            min={Math.min(endFrame, loopStartFrame + 1)}
            max={endFrame}
            value={loopEndFrame}
            disabled={!loopEnabled}
            onChange={(e) => actions.updateRegion({ loopEndFrame: Number(e.target.value) })}
            data-testid="loop-end-input"
          />
        </label>
        <Toggle
          label="Test Convolution IR Latency"
          checked={latencySimulated}
          onChange={(checked) => actions.toggleLatencySimulation(checked)}
          data-testid="latency-sim-toggle"
        />
      </div>

      <div className="dd-control-groups">
        {groups.map((group) => (
          <section key={group.id} className="dd-control-group" data-testid={`control-group-${group.id}`}>
            <h2 className="dd-control-group-title">{group.title}</h2>
            <div className="dd-control-group-row">
              {group.params.map((param) => (
                <BoundKnob key={param.id} parameterId={param.id} accent />
              ))}
            </div>
          </section>
        ))}
      </div>
    </section>
  );
}
