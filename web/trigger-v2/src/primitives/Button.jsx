import React from 'react';

export function Button({
  children,
  variant = 'secondary',
  size = 'md',
  disabled = false,
  type = 'button',
  onClick,
  className = '',
  ...rest
}) {
  return (
    <button
      type={type}
      disabled={disabled}
      onClick={onClick}
      className={`dd-btn dd-btn--${variant} dd-btn--${size} ${className}`.trim()}
      {...rest}
    >
      {children}
    </button>
  );
}
