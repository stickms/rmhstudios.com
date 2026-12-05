/**
 * HoverCard — a preview that opens when the pointer rests on a trigger (or the trigger takes keyboard focus) and
 * stays open while the pointer is on either. Replaces `@radix-ui/react-hover-card`; same Root / Trigger / Content
 * shape. Touch never opens it: a tap is a navigation, and the card would only be in the way.
 */

import * as React from 'react';
import { createPortal } from 'react-dom';

import { usePopPresence } from '@/hooks/usePopPresence';

import { Slot } from './slot';
import { usePopper } from './use-popper';

interface HoverCardContextValue {
  open: boolean;
  openNow(): void;
  closeSoon(): void;
  cancelClose(): void;
  closeNow(): void;
  anchorRef: React.MutableRefObject<HTMLElement | null>;
  contentId: string;
}

const HoverCardContext = React.createContext<HoverCardContextValue | null>(null);

function useHoverCard(part: string): HoverCardContextValue {
  const ctx = React.useContext(HoverCardContext);
  if (!ctx) throw new Error(`<HoverCard.${part}> must be rendered inside <HoverCard.Root>`);
  return ctx;
}

export interface HoverCardRootProps {
  openDelay?: number;
  closeDelay?: number;
  onOpenChange?(open: boolean): void;
  children?: React.ReactNode;
}

function Root({ openDelay = 700, closeDelay = 300, onOpenChange, children }: HoverCardRootProps) {
  const [open, setOpenState] = React.useState(false);
  const timer = React.useRef(0);
  const anchorRef = React.useRef<HTMLElement | null>(null);
  const onChange = React.useRef(onOpenChange);
  onChange.current = onOpenChange;
  const contentId = React.useId();

  const set = React.useCallback((next: boolean) => {
    setOpenState((prev) => {
      if (prev !== next) queueMicrotask(() => onChange.current?.(next));
      return next;
    });
  }, []);
  const clear = React.useCallback(() => window.clearTimeout(timer.current), []);
  React.useEffect(() => clear, [clear]);

  const value = React.useMemo<HoverCardContextValue>(
    () => ({
      open,
      anchorRef,
      contentId,
      openNow: () => {
        clear();
        timer.current = window.setTimeout(() => set(true), openDelay);
      },
      closeSoon: () => {
        clear();
        timer.current = window.setTimeout(() => set(false), closeDelay);
      },
      cancelClose: clear,
      closeNow: () => {
        clear();
        set(false);
      },
    }),
    [open, openDelay, closeDelay, set, clear, contentId],
  );
  return <HoverCardContext value={value}>{children}</HoverCardContext>;
}

function Trigger({
  asChild,
  onPointerEnter,
  onPointerLeave,
  onFocus,
  onBlur,
  ref,
  ...props
}: React.ComponentPropsWithoutRef<'a'> & { asChild?: boolean; ref?: React.Ref<HTMLElement> }) {
  const ctx = useHoverCard('Trigger');
  const Comp = asChild ? Slot : 'a';
  const setRef = React.useCallback(
    (node: HTMLElement | null) => {
      ctx.anchorRef.current = node;
      if (typeof ref === 'function') ref(node);
      else if (ref) (ref as React.MutableRefObject<HTMLElement | null>).current = node;
    },
    [ctx.anchorRef, ref],
  );
  return (
    <Comp
      data-state={ctx.open ? 'open' : 'closed'}
      {...(props as object)}
      ref={setRef as React.Ref<never>}
      onPointerEnter={(event: React.PointerEvent<HTMLElement>) => {
        onPointerEnter?.(event as never);
        if (event.pointerType !== 'touch') ctx.openNow();
      }}
      onPointerLeave={(event: React.PointerEvent<HTMLElement>) => {
        onPointerLeave?.(event as never);
        if (event.pointerType !== 'touch') ctx.closeSoon();
      }}
      onFocus={(event: React.FocusEvent<HTMLElement>) => {
        onFocus?.(event as never);
        ctx.openNow();
      }}
      onBlur={(event: React.FocusEvent<HTMLElement>) => {
        onBlur?.(event as never);
        ctx.closeSoon();
      }}
    />
  );
}

export interface HoverCardContentProps extends React.ComponentPropsWithoutRef<'div'> {
  side?: 'top' | 'bottom';
  align?: 'start' | 'center' | 'end';
  sideOffset?: number;
  /** Where to mount; defaults to `<body>`. */
  container?: HTMLElement | null;
  ref?: React.Ref<HTMLDivElement>;
}

function Content({
  side = 'bottom',
  align = 'center',
  sideOffset = 4,
  container,
  onPointerEnter,
  onPointerLeave,
  ref,
  ...props
}: HoverCardContentProps) {
  const ctx = useHoverCard('Content');
  const panelRef = React.useRef<HTMLDivElement | null>(null);
  const { present, state } = usePopPresence(ctx.open);
  const [mounted, setMounted] = React.useState(false);
  React.useEffect(() => setMounted(true), []);
  usePopper(ctx.open, ctx.anchorRef, panelRef, { side, align, offset: sideOffset });

  React.useEffect(() => {
    if (!ctx.open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') ctx.closeNow();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [ctx]);

  if (!mounted || !present) return null;
  return createPortal(
    <div
      id={ctx.contentId}
      data-state={state}
      {...props}
      ref={(node) => {
        panelRef.current = node;
        if (typeof ref === 'function') ref(node);
        else if (ref) (ref as React.MutableRefObject<HTMLDivElement | null>).current = node;
      }}
      // Hidden until `usePopper` has placed it: the first paint must not show it at the viewport origin.
      style={{ position: 'fixed', top: 0, left: 0, ...props.style }}
      onPointerEnter={(event) => {
        onPointerEnter?.(event);
        ctx.cancelClose();
      }}
      onPointerLeave={(event) => {
        onPointerLeave?.(event);
        if (event.pointerType !== 'touch') ctx.closeSoon();
      }}
    />,
    container ?? document.body,
  );
}

export { Root, Trigger, Content };
