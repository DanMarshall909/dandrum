import React from 'react';
import { Knob } from '../primitives/Knob.jsx';
import { useParameter } from '../state/hooks.mjs';

export function BoundKnob({ parameterId, tone = 'accent', dimmed = false }) {
  const {
    meta,
    value,
    formattedValue,
    editableValue,
    timingBadge,
    beginGesture,
    setValue,
    endGesture,
    stepBy,
    reset,
    commitText,
  } = useParameter(parameterId);

  if (!meta) return null;

  return (
    <div
      className={`dd-bound-control ${dimmed ? 'is-dimmed' : ''}`.trim()}
      data-parameter-id={meta.id}
      title={`${meta.name} (${timingBadge})`}
    >
      <Knob
        label={meta.name}
        value={value}
        defaultValue={meta.normalisedDefaultValue}
        formattedValue={formattedValue}
        editableValue={editableValue}
        min={meta.minValue}
        max={meta.maxValue}
        tone={tone}
        onGestureStart={beginGesture}
        onChange={setValue}
        onGestureEnd={endGesture}
        onStep={stepBy}
        onReset={reset}
        onCommitText={commitText}
      />
    </div>
  );
}
