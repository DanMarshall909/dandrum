import React, { useEffect } from 'react';
import { IconButton } from './IconButton.jsx';

export function Drawer({ open, title, onClose, children, testId }) {
  useEffect(() => {
    if (!open) return undefined;
    const onKey = (e) => {
      if (e.key === 'Escape') onClose?.();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div className="dd-drawer-backdrop" onClick={onClose}>
      <aside
        className="dd-drawer"
        role="dialog"
        aria-label={title}
        data-testid={testId}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="dd-drawer-header">
          <h3 className="dd-drawer-title">{title}</h3>
          <IconButton label="Close drawer" onClick={onClose}>
            ✕
          </IconButton>
        </header>
        <div className="dd-drawer-body">{children}</div>
      </aside>
    </div>
  );
}
