import React from 'react';

export function Toggle({ label, checked, onChange, disabled = false, ...rest }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange?.(!checked)}
      className={`dd-toggle ${checked ? 'is-checked' : ''}`}
      {...rest}
    >
      <span className="dd-toggle-track" aria-hidden="true">
        <span className="dd-toggle-thumb" />
      </span>
      <span className="dd-toggle-label">{label}</span>
    </button>
  );
}
