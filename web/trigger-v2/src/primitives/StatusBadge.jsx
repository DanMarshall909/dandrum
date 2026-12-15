import React from 'react';

export function StatusBadge({ children, tone = 'neutral', className = '', ...rest }) {
  return (
    <span className={`dd-badge dd-badge--${tone} ${className}`.trim()} {...rest}>
      {children}
    </span>
  );
}
