import React from 'react';
import * as RadixMenu from '@radix-ui/react-dropdown-menu';

export const DropdownMenu = RadixMenu.Root;
export const DropdownMenuTrigger = RadixMenu.Trigger;
export const DropdownMenuGroup = RadixMenu.Group;

export const DropdownMenuContent = React.forwardRef<
  HTMLDivElement,
  React.ComponentPropsWithoutRef<typeof RadixMenu.Content>
>(({ className = '', sideOffset = 6, align = 'start', ...rest }, ref) => (
  <RadixMenu.Portal>
    <RadixMenu.Content
      ref={ref}
      sideOffset={sideOffset}
      align={align}
      className={`ui-menu-content ${className}`.trim()}
      {...rest}
    />
  </RadixMenu.Portal>
));
DropdownMenuContent.displayName = 'DropdownMenuContent';

export const DropdownMenuItem = React.forwardRef<
  HTMLDivElement,
  React.ComponentPropsWithoutRef<typeof RadixMenu.Item> & { danger?: boolean }
>(({ className = '', danger = false, ...rest }, ref) => (
  <RadixMenu.Item
    ref={ref}
    className={`ui-menu-item ${danger ? 'is-danger' : ''} ${className}`.trim()}
    {...rest}
  />
));
DropdownMenuItem.displayName = 'DropdownMenuItem';

export const DropdownMenuLabel = React.forwardRef<
  HTMLDivElement,
  React.ComponentPropsWithoutRef<typeof RadixMenu.Label>
>(({ className = '', ...rest }, ref) => (
  <RadixMenu.Label ref={ref} className={`ui-menu-label ${className}`.trim()} {...rest} />
));
DropdownMenuLabel.displayName = 'DropdownMenuLabel';

export const DropdownMenuSeparator = React.forwardRef<
  HTMLDivElement,
  React.ComponentPropsWithoutRef<typeof RadixMenu.Separator>
>(({ className = '', ...rest }, ref) => (
  <RadixMenu.Separator ref={ref} className={`ui-menu-sep ${className}`.trim()} {...rest} />
));
DropdownMenuSeparator.displayName = 'DropdownMenuSeparator';
