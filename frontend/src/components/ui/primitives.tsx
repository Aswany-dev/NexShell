import React, {
  createContext,
  forwardRef,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react';
import * as DialogPrimitive from '@radix-ui/react-dialog';

/**
 * NexShell UI primitives (PR 1 design-system foundation).
 *
 * Radix is used selectively for Dialog only — focus trapping and inert
 * background handling are the genuinely hard accessibility problems.
 * Tooltip, DropdownMenu, and Popover are small token-styled primitives with
 * full keyboard/aria behavior; the Radix versions of all four together cost
 * +45 KB gzipped, over the approved +35 KB budget (measured, see PR).
 * Button/Input/Select are native elements. No Tailwind, no shadcn.
 * All visuals come from tokens in styles/primitives.css.
 *
 * Cloning contract: when a trigger/tooltip clones its child, the child's own
 * event handlers and aria attributes are preserved and composed, never
 * overwritten. A child handler can veto the primitive's behavior with
 * event.preventDefault().
 */

type AnyProps = Record<string, unknown>;

function composeHandlers<E extends { defaultPrevented: boolean }>(
  childHandler: unknown,
  ourHandler: (e: E) => void,
): (e: E) => void {
  return (e: E) => {
    if (typeof childHandler === 'function') {
      (childHandler as (e: E) => void)(e);
    }
    if (!e.defaultPrevented) ourHandler(e);
  };
}

function composeRefs<T>(...refs: unknown[]): React.RefCallback<T> {
  return (node: T | null) => {
    for (const ref of refs) {
      if (typeof ref === 'function') (ref as (n: T | null) => void)(node);
      else if (ref && typeof ref === 'object') {
        (ref as React.MutableRefObject<T | null>).current = node;
      }
    }
  };
}

/* ---------------- Button ---------------- */

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  ({ variant = 'secondary', className = '', type = 'button', ...props }, ref) => (
    <button
      ref={ref}
      type={type}
      className={`nx-btn nx-btn-${variant} ${className}`.trim()}
      {...props}
    />
  ),
);
Button.displayName = 'Button';

/* ---------------- Input / Select ---------------- */

export const Input = forwardRef<HTMLInputElement, React.InputHTMLAttributes<HTMLInputElement>>(
  ({ className = '', ...props }, ref) => (
    <input ref={ref} className={`nx-input ${className}`.trim()} {...props} />
  ),
);
Input.displayName = 'Input';

export const Select = forwardRef<HTMLSelectElement, React.SelectHTMLAttributes<HTMLSelectElement>>(
  ({ className = '', ...props }, ref) => (
    <select ref={ref} className={`nx-select ${className}`.trim()} {...props} />
  ),
);
Select.displayName = 'Select';

/* ---------------- Tooltip ----------------
   Shows on hover (delayed) and keyboard focus (immediate). The child's own
   aria-describedby is merged with the tooltip id, never replaced. Pending
   timers are cleaned up on unmount and on hide. */

export const Tooltip: React.FC<{
  label: string;
  side?: 'top' | 'right' | 'bottom' | 'left';
  children: React.ReactElement;
}> = ({ label, side = 'bottom', children }) => {
  const [open, setOpen] = useState(false);
  const id = useId();
  const timer = useRef<number | null>(null);

  const clearTimer = useCallback(() => {
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
  }, []);

  useEffect(() => clearTimer, [clearTimer]);

  const showDelayed = () => {
    clearTimer();
    timer.current = window.setTimeout(() => setOpen(true), 350);
  };
  const hide = () => {
    clearTimer();
    setOpen(false);
  };

  const child = children as React.ReactElement<AnyProps>;
  const existingDescribedBy = child.props['aria-describedby'] as string | undefined;
  const describedBy = open
    ? [existingDescribedBy, id].filter(Boolean).join(' ')
    : existingDescribedBy;

  return (
    <span
      className="nx-tooltip-wrap"
      onMouseEnter={showDelayed}
      onMouseLeave={hide}
      onFocus={() => {
        clearTimer();
        setOpen(true);
      }}
      onBlur={hide}
      onKeyDown={(e) => {
        if (e.key === 'Escape') hide();
      }}
    >
      {React.cloneElement(child, { 'aria-describedby': describedBy })}
      {open && (
        <span role="tooltip" id={id} className={`nx-tooltip nx-tooltip-${side}`}>
          {label}
        </span>
      )}
    </span>
  );
};

/* ---------------- Dialog (Radix) ---------------- */

export const Dialog = DialogPrimitive.Root;
export const DialogTrigger = DialogPrimitive.Trigger;
export const DialogClose = DialogPrimitive.Close;

export const DialogContent = forwardRef<
  React.ElementRef<typeof DialogPrimitive.Content>,
  React.ComponentPropsWithoutRef<typeof DialogPrimitive.Content>
>(({ className = '', children, ...props }, ref) => (
  <DialogPrimitive.Portal>
    <DialogPrimitive.Overlay className="nx-dialog-overlay" />
    <DialogPrimitive.Content ref={ref} className={`nx-dialog ${className}`.trim()} {...props}>
      {children}
    </DialogPrimitive.Content>
  </DialogPrimitive.Portal>
));
DialogContent.displayName = 'DialogContent';

export const DialogTitle = forwardRef<
  React.ElementRef<typeof DialogPrimitive.Title>,
  React.ComponentPropsWithoutRef<typeof DialogPrimitive.Title>
>(({ className = '', ...props }, ref) => (
  <DialogPrimitive.Title ref={ref} className={`nx-dialog-title ${className}`.trim()} {...props} />
));
DialogTitle.displayName = 'DialogTitle';

export const DialogDescription = forwardRef<
  React.ElementRef<typeof DialogPrimitive.Description>,
  React.ComponentPropsWithoutRef<typeof DialogPrimitive.Description>
>(({ className = '', ...props }, ref) => (
  <DialogPrimitive.Description
    ref={ref}
    className={`nx-dialog-description ${className}`.trim()}
    {...props}
  />
));
DialogDescription.displayName = 'DialogDescription';

/**
 * For dialogs opened from application state rather than a Radix
 * DialogTrigger (updater, challenge creator): Radix has no trigger to
 * return focus to, so capture the opener on mount/open and restore focus
 * to it on close/unmount. Without this, focus falls back to <body>.
 */
export function useRestoreFocusOnClose(active: boolean) {
  const openerRef = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (!active) return;
    openerRef.current = document.activeElement as HTMLElement | null;
    return () => {
      const opener = openerRef.current;
      if (opener && document.contains(opener)) opener.focus();
    };
  }, [active]);
}

/* ---------------- Shared overlay behavior (menu / popover) ----------------
   Outside pointer-down dismisses WITHOUT stealing focus (the click target
   keeps it). Focus leaving the overlay entirely also dismisses. */

function useDismissable(open: boolean, close: () => void) {
  const rootRef = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const onPointer = (e: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) close();
    };
    document.addEventListener('pointerdown', onPointer);
    return () => document.removeEventListener('pointerdown', onPointer);
  }, [open, close]);
  const onBlur = (e: React.FocusEvent) => {
    if (open && !rootRef.current?.contains(e.relatedTarget as Node | null)) close();
  };
  return { rootRef, onBlur };
}

/* ---------------- Dropdown menu ----------------
   WAI-ARIA menu-button pattern:
   - Enter/Space/ArrowDown/click opens and focuses the first enabled item.
   - ArrowUp opens and focuses the last enabled item.
   - Arrow keys cycle, Home/End jump, Tab closes and moves on.
   - Escape closes and restores focus to the trigger; selecting an item does
     the same. Outside-click and focus-leaving close without focus theft.
   - Empty menus and all-disabled menus open safely with focus on the menu. */

type MenuOpenFocus = 'first' | 'last';

interface MenuCtx {
  open: boolean;
  openFocus: MenuOpenFocus;
  contentId: string;
  openMenu: (focus: MenuOpenFocus) => void;
  closeMenu: (restoreFocus: boolean) => void;
  triggerRef: React.RefObject<HTMLButtonElement | null>;
}
const MenuContext = createContext<MenuCtx | null>(null);

export const DropdownMenu: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [open, setOpen] = useState(false);
  const [openFocus, setOpenFocus] = useState<MenuOpenFocus>('first');
  const triggerRef = useRef<HTMLButtonElement>(null);
  const contentId = useId();

  const openMenu = useCallback((focus: MenuOpenFocus) => {
    setOpenFocus(focus);
    setOpen(true);
  }, []);
  const closeMenu = useCallback((restoreFocus: boolean) => {
    setOpen(false);
    if (restoreFocus) triggerRef.current?.focus();
  }, []);
  const dismiss = useCallback(() => closeMenu(false), [closeMenu]);
  const { rootRef, onBlur } = useDismissable(open, dismiss);

  return (
    <MenuContext.Provider
      value={{ open, openFocus, contentId, openMenu, closeMenu, triggerRef }}
    >
      <span className="nx-overlay-wrap" ref={rootRef} onBlur={onBlur}>
        {children}
      </span>
    </MenuContext.Provider>
  );
};

export const DropdownMenuTrigger: React.FC<{ asChild?: boolean; children: React.ReactElement }> = ({
  children,
}) => {
  const ctx = useContext(MenuContext);
  if (!ctx) return children;
  const child = children as React.ReactElement<AnyProps>;
  return React.cloneElement(child, {
    ref: composeRefs<HTMLButtonElement>(child.props.ref, ctx.triggerRef),
    'aria-haspopup': 'menu',
    'aria-expanded': ctx.open,
    'aria-controls': ctx.open ? ctx.contentId : undefined,
    onClick: composeHandlers(child.props.onClick, () => {
      if (ctx.open) ctx.closeMenu(true);
      else ctx.openMenu('first');
    }),
    onKeyDown: composeHandlers<React.KeyboardEvent>(child.props.onKeyDown, (e) => {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        ctx.openMenu('first');
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        ctx.openMenu('last');
      }
    }),
  });
};

export const DropdownMenuContent: React.FC<{
  align?: 'start' | 'end';
  className?: string;
  'aria-label'?: string;
  children: React.ReactNode;
}> = ({ align = 'start', className = '', children, ...props }) => {
  const ctx = useContext(MenuContext);
  const menuRef = useRef<HTMLDivElement>(null);
  const open = ctx?.open ?? false;
  const openFocus = ctx?.openFocus ?? 'first';

  useEffect(() => {
    if (!open) return;
    const items = menuRef.current?.querySelectorAll<HTMLButtonElement>(
      '[role="menuitem"]:not([disabled])',
    );
    if (!items || items.length === 0) {
      menuRef.current?.focus();
      return;
    }
    (openFocus === 'last' ? items[items.length - 1] : items[0]).focus();
  }, [open, openFocus]);

  if (!ctx?.open) return null;

  const items = () =>
    Array.from(
      menuRef.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not([disabled])') ??
        [],
    );

  const onKeyDown = (e: React.KeyboardEvent) => {
    const list = items();
    const idx = list.indexOf(document.activeElement as HTMLButtonElement);
    switch (e.key) {
      case 'Escape':
        e.preventDefault();
        ctx.closeMenu(true);
        break;
      case 'ArrowDown':
        e.preventDefault();
        if (list.length) list[(idx + 1) % list.length].focus();
        break;
      case 'ArrowUp':
        e.preventDefault();
        if (list.length) list[(idx - 1 + list.length) % list.length].focus();
        break;
      case 'Home':
        e.preventDefault();
        list[0]?.focus();
        break;
      case 'End':
        e.preventDefault();
        list[list.length - 1]?.focus();
        break;
      case 'Tab':
        ctx.closeMenu(false);
        break;
    }
  };

  return (
    <div
      ref={menuRef}
      id={ctx.contentId}
      role="menu"
      aria-label={props['aria-label']}
      tabIndex={-1}
      className={`nx-menu nx-overlay-${align} ${className}`.trim()}
      onKeyDown={onKeyDown}
    >
      {children}
    </div>
  );
};

export interface DropdownMenuItemProps
  extends Omit<React.ButtonHTMLAttributes<HTMLButtonElement>, 'onSelect'> {
  onSelect?: () => void;
}

export const DropdownMenuItem: React.FC<DropdownMenuItemProps> = ({
  onSelect,
  disabled,
  className = '',
  onClick,
  children,
  ...props
}) => {
  const ctx = useContext(MenuContext);
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      className={`nx-menu-item ${className}`.trim()}
      onClick={composeHandlers(onClick, () => {
        onSelect?.();
        ctx?.closeMenu(true);
      })}
      {...props}
    >
      {children}
    </button>
  );
};

export const DropdownMenuLabel: React.FC<React.HTMLAttributes<HTMLDivElement>> = ({
  className = '',
  ...props
}) => <div className={`nx-menu-label ${className}`.trim()} {...props} />;

export const DropdownMenuSeparator: React.FC = () => (
  <div role="separator" className="nx-menu-separator" />
);

/* ---------------- Popover ----------------
   Non-modal dialog. Opening moves focus to the first focusable element (or
   the content itself). Escape and PopoverClose restore focus to the
   trigger; outside-click and focus-leaving dismiss without stealing focus.
   Tab is not trapped — it moves through and out, closing on exit. */

interface PopoverCtx {
  open: boolean;
  contentId: string;
  setOpen: (open: boolean) => void;
  closePopover: (restoreFocus: boolean) => void;
  triggerRef: React.RefObject<HTMLButtonElement | null>;
}
const PopoverContext = createContext<PopoverCtx | null>(null);

export const Popover: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const contentId = useId();
  const closePopover = useCallback((restoreFocus: boolean) => {
    setOpen(false);
    if (restoreFocus) triggerRef.current?.focus();
  }, []);
  const dismiss = useCallback(() => closePopover(false), [closePopover]);
  const { rootRef, onBlur } = useDismissable(open, dismiss);
  return (
    <PopoverContext.Provider value={{ open, contentId, setOpen, closePopover, triggerRef }}>
      <span className="nx-overlay-wrap" ref={rootRef} onBlur={onBlur}>
        {children}
      </span>
    </PopoverContext.Provider>
  );
};

export const PopoverTrigger: React.FC<{ asChild?: boolean; children: React.ReactElement }> = ({
  children,
}) => {
  const ctx = useContext(PopoverContext);
  if (!ctx) return children;
  const child = children as React.ReactElement<AnyProps>;
  return React.cloneElement(child, {
    ref: composeRefs<HTMLButtonElement>(child.props.ref, ctx.triggerRef),
    'aria-haspopup': 'dialog',
    'aria-expanded': ctx.open,
    'aria-controls': ctx.open ? ctx.contentId : undefined,
    onClick: composeHandlers(child.props.onClick, () => {
      if (ctx.open) ctx.closePopover(true);
      else ctx.setOpen(true);
    }),
  });
};

export const PopoverClose: React.FC<{ children: React.ReactElement }> = ({ children }) => {
  const ctx = useContext(PopoverContext);
  if (!ctx) return children;
  const child = children as React.ReactElement<AnyProps>;
  return React.cloneElement(child, {
    onClick: composeHandlers(child.props.onClick, () => ctx.closePopover(true)),
  });
};

export const PopoverContent: React.FC<{
  align?: 'start' | 'end';
  className?: string;
  'aria-label'?: string;
  children: React.ReactNode;
}> = ({ align = 'start', className = '', children, ...props }) => {
  const ctx = useContext(PopoverContext);
  const contentRef = useRef<HTMLDivElement>(null);
  const open = ctx?.open ?? false;

  useEffect(() => {
    if (!open) return;
    const first = contentRef.current?.querySelector<HTMLElement>(
      'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    );
    (first ?? contentRef.current)?.focus();
  }, [open]);

  if (!ctx?.open) return null;
  return (
    <div
      ref={contentRef}
      id={ctx.contentId}
      role="dialog"
      aria-label={props['aria-label']}
      tabIndex={-1}
      className={`nx-popover nx-overlay-${align} ${className}`.trim()}
      onKeyDown={(e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          ctx.closePopover(true);
        }
      }}
    >
      {children}
    </div>
  );
};
