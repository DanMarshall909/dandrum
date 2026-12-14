import React from 'react';
import { Toggle } from '../primitives/Toggle.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { useParameter } from '../state/hooks.mjs';

export function BoundToggle({ parameterId }) {
  const { meta, value, timingBadge, setValue } = useParameter(parameterId);
  if (!meta) return null;

  return (
    <div className="dd-bound-toggle" data-parameter-id={meta.id}>
      <Toggle
        label={meta.name}
        checked={value >= 0.5}
        onChange={(checked) => setValue(checked ? 1 : 0)}
      />
      <StatusBadge tone="neutral">{timingBadge}</StatusBadge>
    </div>
  );
}
