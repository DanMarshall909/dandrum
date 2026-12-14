import React from 'react';

function dbToPercent(db) {
  const clamped = Math.min(6, Math.max(-90, Number.isFinite(db) ? db : -90));
  return Math.max(0, Math.min(100, ((clamped + 60) / 66) * 100));
}

export function Meter({ peaksDb = [-90, -90] }) {
  const [left, right] = peaksDb;
  const maxDb = Math.max(left, right);
  const displayDb = maxDb <= -89 ? '-∞' : `${maxDb.toFixed(1)} dB`;

  return (
    <div className="dd-meter" aria-label="Stereo output level meter" data-testid="output-meter">
      <div className="dd-meter-bars">
        <div className="dd-meter-bar">
          <div className="dd-meter-fill" style={{ width: `${dbToPercent(left)}%` }} />
        </div>
        <div className="dd-meter-bar">
          <div className="dd-meter-fill" style={{ width: `${dbToPercent(right)}%` }} />
        </div>
      </div>
      <span className="dd-meter-readout">{displayDb}</span>
    </div>
  );
}
