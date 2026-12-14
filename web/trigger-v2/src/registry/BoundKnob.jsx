import React from 'react';
import { Knob } from '../primitives/Knob.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { useParameter } from '../state/hooks.mjs';

export function BoundKnob({ parameterId, accent }) {
  const {
    meta,
    value,
    formattedValue,
    timingBadge,
    beginGesture,
    setValue,
    endGesture,
    stepBy,
    reset,
  } = useParameter(parameterId);

  if (!meta) return null;

  return (
    <div
      className="dd-bound-control"
      data-parameter-id={meta.id}
      title={`${meta.name} (${timingBadge})`}
    >
      <Knob
        label={meta.name}
        value={value}
        defaultValue={meta.normalisedDefaultValue}
        formattedValue={formattedValue}
        min={meta.minValue}
        max={meta.maxValue}
        accent={accent}
        onGestureStart={beginGesture}
        onChange={setValue}
        onGestureEnd={endGesture}
        onStep={stepBy}
        onReset={reset}
      />
      {meta.updateTiming !== 'realtime' && (
        <StatusBadge tone="neutral">{timingBadge}</StatusBadge>
      )}
    </div>
  );
}
