import React from 'react';
import { Button } from '../primitives/Button.jsx';
import { Drawer } from '../primitives/Drawer.jsx';
import { StatusBadge } from '../primitives/StatusBadge.jsx';
import { useFaultLog } from '../state/hooks.mjs';

export function FaultLogDrawer() {
  const { faults, isOpen, setOpen, clearFaults } = useFaultLog();

  return (
    <Drawer open={isOpen} title="Structured Fault Log" onClose={() => setOpen(false)} testId="fault-log-drawer">
      <div className="dd-fault-toolbar">
        <span>{faults.length} recorded</span>
        <Button size="sm" disabled={faults.length === 0} onClick={clearFaults} data-testid="clear-faults-btn">
          Clear
        </Button>
      </div>
      {faults.length === 0 ? (
        <p className="dd-fault-empty">No faults recorded in this session.</p>
      ) : (
        <ul className="dd-fault-list">
          {faults.map((fault) => (
            <li key={fault.id} className="dd-fault-item" data-testid="fault-entry">
              <div className="dd-fault-head">
                <StatusBadge tone="error">{fault.code}</StatusBadge>
                <span className="dd-fault-time">{fault.timestamp}</span>
              </div>
              <p className="dd-fault-msg">{fault.message}</p>
              <div className="dd-fault-meta">
                {fault.revision !== undefined && <span>rev {fault.revision}</span>}
                {fault.generation !== undefined && <span>gen {fault.generation}</span>}
              </div>
            </li>
          ))}
        </ul>
      )}
    </Drawer>
  );
}
