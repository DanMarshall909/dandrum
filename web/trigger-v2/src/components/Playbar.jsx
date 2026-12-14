import React, { useEffect, useState } from 'react';
import { Toggle } from '../primitives/Toggle.jsx';
import { useActions, useSelection } from '../state/hooks.mjs';

const NOTES = [
  { note: 60, label: 'C3', key: 'KeyA', keyHint: 'A' },
  { note: 62, label: 'D3', key: 'KeyS', keyHint: 'S' },
  { note: 64, label: 'E3', key: 'KeyD', keyHint: 'D' },
  { note: 65, label: 'F3', key: 'KeyF', keyHint: 'F' },
  { note: 67, label: 'G3', key: 'KeyG', keyHint: 'G' },
  { note: 69, label: 'A3', key: 'KeyH', keyHint: 'H' },
  { note: 71, label: 'B3', key: 'KeyJ', keyHint: 'J' },
  { note: 72, label: 'C4', key: 'KeyK', keyHint: 'K' },
];

export function Playbar() {
  const { activeNotes, qwertyEnabled } = useSelection();
  const actions = useActions();
  const [velocity, setVelocity] = useState(0.85);

  useEffect(() => {
    if (!qwertyEnabled) return undefined;
    const onKeyDown = (e) => {
      if (e.repeat || e.target?.tagName === 'INPUT' || e.target?.tagName === 'TEXTAREA') return;
      const mapping = NOTES.find((item) => item.key === e.code);
      if (mapping) {
        e.preventDefault();
        actions.noteOn(mapping.note, velocity);
      }
    };
    const onKeyUp = (e) => {
      const mapping = NOTES.find((item) => item.key === e.code);
      if (mapping) actions.noteOff(mapping.note);
    };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
    };
  }, [actions, qwertyEnabled, velocity]);

  return (
    <footer className="dd-playbar" data-testid="playbar">
      <div className="dd-playbar-keys">
        {NOTES.map((item) => {
          const isActive = activeNotes.has(item.note);
          return (
            <button
              key={item.note}
              type="button"
              className={`dd-pad ${isActive ? 'is-active' : ''}`}
              data-testid={`note-pad-${item.note}`}
              onPointerDown={() => actions.noteOn(item.note, velocity)}
              onPointerUp={() => actions.noteOff(item.note)}
              onPointerLeave={() => isActive && actions.noteOff(item.note)}
              onKeyDown={(e) => e.key === 'Enter' && actions.noteOn(item.note, velocity)}
            >
              <span>{item.label}</span>
              <small>{item.keyHint}</small>
            </button>
          );
        })}
      </div>

      <div className="dd-playbar-meta">
        <label className="dd-field dd-field--inline">
          <span>Vel</span>
          <input
            type="range"
            min="0.1"
            max="1"
            step="0.05"
            value={velocity}
            onChange={(e) => setVelocity(Number(e.target.value))}
          />
          <span>{Math.round(velocity * 127)}</span>
        </label>
        <Toggle
          label="QWERTY Audition"
          checked={qwertyEnabled}
          onChange={actions.setQwertyEnabled}
          data-testid="qwerty-toggle"
        />
      </div>
    </footer>
  );
}
