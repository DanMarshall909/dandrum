import React, { useEffect, useState } from 'react';
import { Toggle } from '../primitives/Toggle.jsx';
import { useActions, usePatch, useSelection } from '../state/hooks.mjs';

export function Playbar() {
  const { activeNotes, qwertyEnabled } = useSelection();
  const { playbarPads } = usePatch();
  const actions = useActions();
  const [velocity, setVelocity] = useState(0.85);

  useEffect(() => {
    if (!qwertyEnabled) return undefined;
    const onKeyDown = (e) => {
      if (e.repeat || e.target?.tagName === 'INPUT' || e.target?.tagName === 'TEXTAREA') return;
      const mapping = playbarPads.find((item) => item.key === e.code);
      if (mapping) {
        e.preventDefault();
        actions.noteOn(mapping.note, velocity);
      }
    };
    const onKeyUp = (e) => {
      const mapping = playbarPads.find((item) => item.key === e.code);
      if (mapping) actions.noteOff(mapping.note);
    };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
    };
  }, [actions, playbarPads, qwertyEnabled, velocity]);

  return (
    <footer className="dd-playbar" data-testid="playbar">
      <div className="dd-playbar-keys">
        {playbarPads.map((item) => {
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
