import React from 'react';
import { usePatch } from '../state/hooks.mjs';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { BoundKnob } from './BoundKnob.jsx';
import { BoundToggle } from './BoundToggle.jsx';

export function MetadataAutoPanel({ moduleId, moduleType, parameters: explicitParams }) {
  const patch = usePatch();
  const params = explicitParams ?? patch.parameters;
  const title = moduleId || moduleType || patch.document?.instrumentId || 'Module';

  return (
    <section className="dd-panel dd-auto-panel" data-testid="metadata-auto-panel">
      <header className="dd-panel-header">
        <div>
          <h2 className="dd-panel-title">{title}</h2>
          <p className="dd-panel-subtitle">Altitude 1 · Auto-generated from ParameterMetadata</p>
        </div>
        <StatusBadge tone="accent">{moduleType ?? 'generic'}</StatusBadge>
      </header>
      <div className="dd-control-groups">
        <section className="dd-control-group">
          <h2 className="dd-control-group-title">Parameters</h2>
          <div className="dd-control-group-row">
            {params.map((meta) =>
              meta.valueType === 'bool' ? (
                <BoundToggle key={meta.id} parameterId={meta.id} />
              ) : (
                <BoundKnob key={meta.id} parameterId={meta.id} />
              ),
            )}
          </div>
        </section>
      </div>
    </section>
  );
}
