import React from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'subtle' | 'danger';
export type ButtonSize = 'xs' | 'sm' | 'md';

interface Props extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  active?: boolean;
  iconOnly?: boolean;
}

export const Button = React.forwardRef<HTMLButtonElement, Props>(
  (
    {
      variant = 'secondary',
      size = 'sm',
      active = false,
      iconOnly = false,
      className = '',
      type = 'button',
      ...rest
    },
    ref,
  ) => (
    <button
      ref={ref}
      type={type}
      className={`ui-btn ui-btn-${variant} ui-btn-${size} ${active ? 'is-active' : ''} ${iconOnly ? 'is-icon' : ''} ${className}`.trim()}
      {...rest}
    />
  ),
);

Button.displayName = 'Button';
