import React from 'react';
import * as RadixDialog from '@radix-ui/react-dialog';
import { X } from 'lucide-react';

export const Dialog = RadixDialog.Root;
export const DialogTrigger = RadixDialog.Trigger;
export const DialogClose = RadixDialog.Close;

interface ContentProps extends React.ComponentPropsWithoutRef<typeof RadixDialog.Content> {
  size?: 'sm' | 'md' | 'lg';
}

export const DialogContent = React.forwardRef<HTMLDivElement, ContentProps>(
  ({ className = '', size = 'md', children, ...rest }, ref) => (
    <RadixDialog.Portal>
      <RadixDialog.Overlay className="ui-dialog-overlay" />
      <RadixDialog.Content
        ref={ref}
        className={`ui-dialog-content ui-dialog-${size} ${className}`.trim()}
        {...rest}
      >
        {children}
      </RadixDialog.Content>
    </RadixDialog.Portal>
  ),
);
DialogContent.displayName = 'DialogContent';

export const DialogHeader: React.FC<{
  children: React.ReactNode;
  hideClose?: boolean;
}> = ({ children, hideClose = false }) => (
  <div className="ui-dialog-header">
    <div className="ui-dialog-header-text">{children}</div>
    {!hideClose && (
      <RadixDialog.Close className="ui-icon-close" aria-label="Close dialog">
        <X size={15} strokeWidth={1.7} />
      </RadixDialog.Close>
    )}
  </div>
);

export const DialogTitle = React.forwardRef<
  HTMLHeadingElement,
  React.ComponentPropsWithoutRef<typeof RadixDialog.Title>
>(({ className = '', ...rest }, ref) => (
  <RadixDialog.Title ref={ref} className={`ui-dialog-title ${className}`.trim()} {...rest} />
));
DialogTitle.displayName = 'DialogTitle';

export const DialogDescription = React.forwardRef<
  HTMLParagraphElement,
  React.ComponentPropsWithoutRef<typeof RadixDialog.Description>
>(({ className = '', ...rest }, ref) => (
  <RadixDialog.Description
    ref={ref}
    className={`ui-dialog-desc ${className}`.trim()}
    {...rest}
  />
));
DialogDescription.displayName = 'DialogDescription';

export const DialogBody: React.FC<{
  children: React.ReactNode;
  className?: string;
}> = ({ children, className = '' }) => (
  <div className={`ui-dialog-body ${className}`.trim()}>{children}</div>
);

export const DialogFooter: React.FC<{
  children: React.ReactNode;
  className?: string;
}> = ({ children, className = '' }) => (
  <div className={`ui-dialog-footer ${className}`.trim()}>{children}</div>
);
