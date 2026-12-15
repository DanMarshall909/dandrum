import React, { useState } from 'react';
import { Button } from '../primitives/Button.jsx';
import { Meter } from '../primitives/Meter.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { Toggle } from '../primitives/Toggle.jsx';
import { useActions, useFaultLog, usePatch, useTelemetry } from '../state/hooks.mjs';

export function HeaderBar() {
  const { mode, history } = usePatch();
  const telemetry = useTelemetry();
  const { faults, setOpen } = useFaultLog();
  const actions = useActions();
  const [latencyOpen, setLatencyOpen] = useState(false);

  const latency = telemetry.latency ?? { totalSamples: 0, totalMs: 0, contributors: [], compensations: [] };
  const hasLatency = (latency.totalSamples ?? 0) > 0;

  return (
    <header className="dd-header">
      <div className="dd-header-brand">
        <span className="dd-brand-title">dandrum · Trigger</span>
        <StatusBadge tone={mode === 'native' ? 'ok' : 'accent'}>
          {mode === 'native' ? 'Native Engine' : 'Browser Preview'}
        </StatusBadge>
      </div>

      <div className="dd-header-controls">
        <div className="dd-history-group">
          <Button size="sm" disabled={history.undoCount === 0} onClick={actions.undo} data-testid="undo-btn">
            Undo ({history.undoCount})
          </Button>
          <Button size="sm" disabled={history.redoCount === 0} onClick={actions.redo} data-testid="redo-btn">
            Redo ({history.redoCount})
          </Button>
        </div>

        <Meter peaksDb={telemetry.outputPeaksDb} />

        <div className="dd-latency-anchor">
          <button
            type="button"
            className={`dd-latency-badge ${hasLatency ? 'is-nonzero' : ''}`}
            data-testid="latency-badge"
            aria-expanded={latencyOpen}
            onClick={() => setLatencyOpen((v) => !v)}
          >
            <span>Latency</span>
            <strong>{latency.totalSamples ?? 0} smp ({Number(latency.totalMs ?? 0).toFixed(1)} ms)</strong>
          </button>
          {latencyOpen && (
            <div className="dd-popover" role="dialog" aria-label="Latency attribution" data-testid="latency-popover">
              <div className="dd-popover-title">
                <span>Pipeline Latency Attribution</span>
                <span>{latency.sampleRateHz} Hz</span>
              </div>
              {latency.contributors.length === 0 ? (
                <p className="dd-popover-empty">Zero latency (0 samples on critical path)</p>
              ) : (
                <ul className="dd-latency-list">
                  {latency.contributors.map((c) => (
                    <li key={`${c.regionPath ?? 'root'}-${c.nodeId}`} className="dd-latency-row">
                      <span>{c.nodeId} ({c.definition})</span>
                      <span>{c.samples} smp · {Number(c.ms).toFixed(2)} ms</span>
                      {c.criticalPath && <StatusBadge tone="warn">Critical</StatusBadge>}
                    </li>
                  ))}
                </ul>
              )}
              {latency.compensations?.length > 0 && (
                <div className="dd-latency-comp">
                  <span>Compensations: {latency.compensations.length} delay branch</span>
                </div>
              )}
              {mode === 'preview' && (
                <div className="dd-popover-footer">
                  <Toggle
                    label="Preview downstream IR (+512 smp)"
                    checked={hasLatency}
                    onChange={(checked) => actions.toggleLatencySimulation(checked)}
                    data-testid="latency-sim-toggle"
                  />
                </div>
              )}
            </div>
          )}
        </div>

        <Button
          size="sm"
          variant={faults.length > 0 ? 'danger' : 'secondary'}
          onClick={() => setOpen(true)}
          data-testid="fault-log-btn"
        >
          Faults ({faults.length})
        </Button>
      </div>
    </header>
  );
}
