import React, { useEffect, useRef, useState } from 'react';

function polarToCartesian(cx, cy, r, angleDeg) {
  const rad = ((angleDeg - 90) * Math.PI) / 180;
  return { x: cx + r * Math.cos(rad), y: cy + r * Math.sin(rad) };
}

function describeArc(cx, cy, r, startAngle, endAngle) {
  const start = polarToCartesian(cx, cy, r, endAngle);
  const end = polarToCartesian(cx, cy, r, startAngle);
  const largeArc = endAngle - startAngle <= 180 ? '0' : '1';
  return `M ${start.x} ${start.y} A ${r} ${r} 0 ${largeArc} 0 ${end.x} ${end.y}`;
}

export function Knob({
  label,
  value = 0,
  defaultValue = 0,
  formattedValue,
  editableValue,
  min = 0,
  max = 1,
  tone = 'accent',
  onGestureStart,
  onChange,
  onGestureEnd,
  onStep,
  onReset,
  onCommitText,
}) {
  const dragRef = useRef(null);
  const inputRef = useRef(null);
  const cancelledRef = useRef(false);
  const [dragging, setDragging] = useState(false);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState('');

  useEffect(() => {
    if (editing) {
      inputRef.current?.focus();
      inputRef.current?.select();
    }
  }, [editing]);

  const clamped = Math.min(1, Math.max(0, Number.isFinite(value) ? value : 0));
  const startDeg = -135;
  const endDeg = 135;
  const sweepDeg = startDeg + clamped * (endDeg - startDeg);
  const physicalNow = min + clamped * (max - min);
  const pointerEnd = polarToCartesian(32, 32, 16, sweepDeg);

  const openEditor = () => {
    if (!onCommitText) return;
    cancelledRef.current = false;
    setDraft(editableValue ?? formattedValue ?? '');
    setEditing(true);
  };

  const commitEditor = () => {
    if (cancelledRef.current) {
      cancelledRef.current = false;
      return;
    }
    setEditing(false);
    onCommitText?.(draft);
  };

  const handlePointerDown = (e) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture?.(e.pointerId);
    dragRef.current = { startY: e.clientY, startValue: clamped };
    setDragging(true);
    onGestureStart?.();
  };

  const handlePointerMove = (e) => {
    if (!dragRef.current) return;
    const dy = dragRef.current.startY - e.clientY;
    const sensitivity = e.shiftKey ? 450 : 140;
    const next = Math.min(1, Math.max(0, dragRef.current.startValue + dy / sensitivity));
    onChange?.(next);
  };

  const finishDrag = () => {
    if (!dragRef.current) return;
    dragRef.current = null;
    setDragging(false);
    onGestureEnd?.();
  };

  const handleKeyDown = (e) => {
    const mult = e.shiftKey ? 5 : 1;
    if (e.key === 'Enter') {
      e.preventDefault();
      openEditor();
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowRight') {
      e.preventDefault();
      onStep?.(1 * mult);
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') {
      e.preventDefault();
      onStep?.(-1 * mult);
    } else if (e.key === 'Home') {
      e.preventDefault();
      onChange?.(0);
    } else if (e.key === 'End') {
      e.preventDefault();
      onChange?.(1);
    }
  };

  return (
    <div className="dd-knob-wrap">
      <div
        role="slider"
        tabIndex={0}
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={Number(physicalNow.toFixed(3))}
        aria-valuetext={formattedValue}
        className={`dd-knob ${dragging ? 'is-dragging' : ''}`}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={finishDrag}
        onPointerCancel={finishDrag}
        onDoubleClick={() => (onReset ? onReset() : onChange?.(defaultValue))}
        onKeyDown={handleKeyDown}
      >
        <svg viewBox="0 0 64 64" width="60" height="60" aria-hidden="true">
          <path d={describeArc(32, 32, 24, startDeg, endDeg)} className="dd-knob-track" />
          {clamped > 0.005 && (
            <path
              d={describeArc(32, 32, 24, startDeg, sweepDeg)}
              className={`dd-knob-arc dd-knob-arc--${tone}`}
            />
          )}
          <circle cx="32" cy="32" r="18" className="dd-knob-cap" />
          <line x1="32" y1="32" x2={pointerEnd.x} y2={pointerEnd.y} className="dd-knob-indicator" />
        </svg>
      </div>
      <span className="dd-knob-label">{label}</span>
      {editing ? (
        <input
          ref={inputRef}
          type="text"
          aria-label={`Edit ${label}`}
          className="dd-knob-input"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commitEditor}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              commitEditor();
            } else if (e.key === 'Escape') {
              e.preventDefault();
              cancelledRef.current = true;
              setEditing(false);
            }
          }}
        />
      ) : (
        <button
          type="button"
          className="dd-knob-value"
          aria-label={`${label} value ${formattedValue}`}
          title="Click to type a value"
          onClick={openEditor}
        >
          {formattedValue}
        </button>
      )}
    </div>
  );
}
