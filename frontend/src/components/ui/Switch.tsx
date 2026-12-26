import React from 'react';
import * as RadixSwitch from '@radix-ui/react-switch';

export const Switch = React.forwardRef<
  HTMLButtonElement,
  React.ComponentPropsWithoutRef<typeof RadixSwitch.Root>
>(({ className = '', ...rest }, ref) => (
  <RadixSwitch.Root ref={ref} className={`ui-switch ${className}`.trim()} {...rest}>
    <RadixSwitch.Thumb className="ui-switch-thumb" />
  </RadixSwitch.Root>
));

Switch.displayName = 'Switch';
