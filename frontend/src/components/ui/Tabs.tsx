import React from 'react';
import * as RadixTabs from '@radix-ui/react-tabs';

export const Tabs = RadixTabs.Root;

export const TabsList = React.forwardRef<
  HTMLDivElement,
  React.ComponentPropsWithoutRef<typeof RadixTabs.List>
>(({ className = '', ...rest }, ref) => (
  <RadixTabs.List ref={ref} className={`ui-tabs-list ${className}`.trim()} {...rest} />
));
TabsList.displayName = 'TabsList';

export const TabsTrigger = React.forwardRef<
  HTMLButtonElement,
  React.ComponentPropsWithoutRef<typeof RadixTabs.Trigger>
>(({ className = '', ...rest }, ref) => (
  <RadixTabs.Trigger ref={ref} className={`ui-tabs-trigger ${className}`.trim()} {...rest} />
));
TabsTrigger.displayName = 'TabsTrigger';

export const TabsContent = React.forwardRef<
  HTMLDivElement,
  React.ComponentPropsWithoutRef<typeof RadixTabs.Content>
>(({ className = '', ...rest }, ref) => (
  <RadixTabs.Content ref={ref} className={`ui-tabs-content ${className}`.trim()} {...rest} />
));
TabsContent.displayName = 'TabsContent';
