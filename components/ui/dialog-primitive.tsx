/**
 * Dialog primitive — the unstyled modal surface under `Dialog`, `Sheet` and every bespoke overlay.
 *
 * Replaces `@radix-ui/react-dialog` with the same compound API (Root, Trigger, Portal, Overlay, Content, Title,
 * Description, Close), so `import * as DialogPrimitive from '@/components/ui/dialog-primitive'` is the whole migration
 * at a call site. What it keeps, because callers depend on it:
 *
 *  - **Presence.** `Portal` holds its children through the exit animation: it waits for `animationend` on the content
 *    when the closed state declares one (`dialog.css`, `sheet.css`), and unmounts at once when it does not.
 *  - **Layers.** Escape and an outside press reach only the top surface (`overlay-layers.ts`). `onEscapeKeyDown`,
 *    `onPointerDownOutside`, `onFocusOutside` and `onInteractOutside` are cancelable events, as before; the outside
 *    ones are dispatched on the pressed element, so `event.target` is what was pressed.
 *  - **Focus.** A modal traps Tab and focus; `onOpenAutoFocus` / `onCloseAutoFocus` are cancelable. Closing returns
 *    focus to the trigger, or to whatever had focus when it opened.
 *  - **Modality.** `modal` (the default) locks page scroll, sets `aria-hidden` on everything else and turns off
 *    pointer events on `<body>`; `modal={false}` is a plain layer (no overlay, no trap, no lock) that dismisses when
 *    focus leaves it.
 */

import * as React from 'react';
import { createPortal } from 'react-dom';

import { Slot } from './slot';
import {
  focusFirstIn,
  hideOutside,
  isInBranch,
  isTopLayer,
  lockBody,
  pushLayer,
  tabbablesIn,
  type OverlayLayer,
} from './overlay-layers';

const useIsoLayoutEffect = typeof window !== 'undefined' ? React.useLayoutEffect : React.useEffect;

type DivProps = Omit<React.ComponentPropsWithoutRef<'div'>, 'ref'> & { ref?: React.Ref<HTMLDivElement>; asChild?: boolean };
type ButtonProps = Omit<React.ComponentPropsWithoutRef<'button'>, 'ref'> & {
  ref?: React.Ref<HTMLButtonElement>;
  asChild?: boolean;
};

/** What `onPointerDownOutside` / `onFocusOutside` / `onInteractOutside` receive. `target` is the element pressed. */
export type InteractOutsideEvent = CustomEvent<{ originalEvent: PointerEvent | FocusEvent }>;

// --- Plumbing ---------------------------------------------------------------------------------------------------

function setRef<T>(ref: React.Ref<T> | undefined, value: T | null) {
  if (typeof ref === 'function') ref(value);
  else if (ref) (ref as React.MutableRefObject<T | null>).current = value;
}

function useComposedRefs<T>(a: React.Ref<T> | undefined, b: React.Ref<T> | undefined, c?: React.Ref<T> | undefined): React.RefCallback<T> {
  return React.useCallback(
    (node: T | null) => {
      setRef(a, node);
      setRef(b, node);
      setRef(c, node);
    },
    [a, b, c],
  );
}

/** The latest value, readable from an effect that must not re-run when it changes. */
function useLatest<T>(value: T): React.RefObject<T> {
  const ref = React.useRef(value);
  ref.current = value;
  return ref;
}

/** Dispatches a cancelable event on `target`, handing it to the given handlers. */
function dispatchCancelable<E extends Event>(
  target: EventTarget,
  type: string,
  handlers: Array<((event: E) => void) | undefined>,
  detail?: unknown,
): E {
  const event = new CustomEvent(type, { bubbles: false, cancelable: true, detail }) as unknown as E;
  const listeners = handlers.filter((h): h is (event: E) => void => !!h) as unknown as EventListener[];
  for (const listener of listeners) target.addEventListener(type, listener, { once: true });
  target.dispatchEvent(event);
  for (const listener of listeners) target.removeEventListener(type, listener);
  return event;
}

// --- Context ----------------------------------------------------------------------------------------------------

interface DialogContextValue {
  open: boolean;
  setOpen(open: boolean): void;
  modal: boolean;
  triggerRef: React.MutableRefObject<HTMLButtonElement | null>;
  contentRef: React.MutableRefObject<HTMLElement | null>;
  contentId: string;
  titleId: string;
  descriptionId: string;
}

const DialogContext = React.createContext<DialogContextValue | null>(null);
/** Present only below a `Portal`, which owns presence; a bare `Content` mounts and unmounts with `open`. */
const PortalContext = React.createContext(false);

function useDialogContext(part: string): DialogContextValue {
  const ctx = React.useContext(DialogContext);
  if (!ctx) throw new Error(`<${part}> must be rendered inside <DialogPrimitive.Root>`);
  return ctx;
}

// --- Root -------------------------------------------------------------------------------------------------------

export interface RootProps {
  open?: boolean;
  defaultOpen?: boolean;
  onOpenChange?(open: boolean): void;
  modal?: boolean;
  children?: React.ReactNode;
}

function Root({ open: openProp, defaultOpen = false, onOpenChange, modal = true, children }: RootProps) {
  const [uncontrolled, setUncontrolled] = React.useState(defaultOpen);
  const controlled = openProp !== undefined;
  const open = controlled ? openProp : uncontrolled;
  const onChange = useLatest(onOpenChange);
  const openRef = useLatest(open);
  const setOpen = React.useCallback(
    (next: boolean) => {
      if (next === openRef.current) return;
      if (!controlled) setUncontrolled(next);
      onChange.current?.(next);
    },
    [controlled, onChange, openRef],
  );
  const id = React.useId();
  const triggerRef = React.useRef<HTMLButtonElement | null>(null);
  const contentRef = React.useRef<HTMLElement | null>(null);
  const value = React.useMemo<DialogContextValue>(
    () => ({
      open,
      setOpen,
      modal,
      triggerRef,
      contentRef,
      contentId: `${id}-content`,
      titleId: `${id}-title`,
      descriptionId: `${id}-description`,
    }),
    [open, setOpen, modal, id],
  );
  return <DialogContext value={value}>{children}</DialogContext>;
}
Root.displayName = 'Dialog';

// --- Trigger / Close / Title / Description ----------------------------------------------------------------------

function Trigger({ asChild, onClick, ref, ...props }: ButtonProps) {
  const ctx = useDialogContext('DialogPrimitive.Trigger');
  const composed = useComposedRefs(ref, ctx.triggerRef);
  const Comp = asChild ? Slot : 'button';
  return (
    <Comp
      type={asChild ? undefined : 'button'}
      aria-haspopup="dialog"
      aria-expanded={ctx.open}
      aria-controls={ctx.open ? ctx.contentId : undefined}
      data-state={ctx.open ? 'open' : 'closed'}
      {...(props as object)}
      ref={composed as React.Ref<never>}
      onClick={(event: React.MouseEvent<HTMLButtonElement>) => {
        onClick?.(event);
        if (!event.defaultPrevented) ctx.setOpen(!ctx.open);
      }}
    />
  );
}
Trigger.displayName = 'DialogTrigger';

function Close({ asChild, onClick, ref, ...props }: ButtonProps) {
  const ctx = useDialogContext('DialogPrimitive.Close');
  const Comp = asChild ? Slot : 'button';
  return (
    <Comp
      type={asChild ? undefined : 'button'}
      {...(props as object)}
      ref={ref as React.Ref<never>}
      onClick={(event: React.MouseEvent<HTMLButtonElement>) => {
        onClick?.(event);
        if (!event.defaultPrevented) ctx.setOpen(false);
      }}
    />
  );
}
Close.displayName = 'DialogClose';

function Title({ asChild, ref, ...props }: Omit<React.ComponentPropsWithoutRef<'h2'>, 'ref'> & { ref?: React.Ref<HTMLHeadingElement>; asChild?: boolean }) {
  const ctx = useDialogContext('DialogPrimitive.Title');
  const Comp = asChild ? Slot : 'h2';
  return <Comp id={ctx.titleId} {...(props as object)} ref={ref as React.Ref<never>} />;
}
Title.displayName = 'DialogTitle';

function Description({ asChild, ref, ...props }: Omit<React.ComponentPropsWithoutRef<'p'>, 'ref'> & { ref?: React.Ref<HTMLParagraphElement>; asChild?: boolean }) {
  const ctx = useDialogContext('DialogPrimitive.Description');
  const Comp = asChild ? Slot : 'p';
  return <Comp id={ctx.descriptionId} {...(props as object)} ref={ref as React.Ref<never>} />;
}
Description.displayName = 'DialogDescription';

// --- Portal + presence ------------------------------------------------------------------------------------------

export interface PortalProps {
  /** Where to mount; defaults to `<body>`. A scoped palette (`.app-theme`) passes its own root here. */
  container?: HTMLElement | null;
  children?: React.ReactNode;
}

/**
 * Mount while open, and through the exit animation. When `open` turns false it looks at the content's computed
 * `animation-name` (the closed-state CSS declares one) and waits for `animationend`; with none it unmounts at once.
 */
function usePresence(open: boolean, nodeRef: React.RefObject<HTMLElement | null>): boolean {
  const [present, setPresent] = React.useState(open);
  if (open && !present) setPresent(true);

  useIsoLayoutEffect(() => {
    if (open) return;
    const node = nodeRef.current;
    if (!node) {
      setPresent(false);
      return;
    }
    const style = getComputedStyle(node);
    if (style.animationName === 'none' || style.display === 'none') {
      setPresent(false);
      return;
    }
    const finish = () => setPresent(false);
    const onEnd = (event: AnimationEvent) => {
      if (event.target === node) finish();
    };
    node.addEventListener('animationend', onEnd);
    node.addEventListener('animationcancel', onEnd);
    // Never trap a surface in the DOM: the animation's own duration plus a frame is the most it can take.
    const duration = parseFloat(style.animationDuration) * (style.animationDuration.endsWith('ms') ? 1 : 1000) || 0;
    const timer = window.setTimeout(finish, duration + 100);
    return () => {
      node.removeEventListener('animationend', onEnd);
      node.removeEventListener('animationcancel', onEnd);
      window.clearTimeout(timer);
    };
  }, [open, nodeRef]);

  return open || present;
}

function Portal({ container, children }: PortalProps) {
  const ctx = useDialogContext('DialogPrimitive.Portal');
  const [mounted, setMounted] = React.useState(false);
  useIsoLayoutEffect(() => setMounted(true), []);
  const present = usePresence(ctx.open, ctx.contentRef);
  if (!mounted || !present) return null;
  return createPortal(<PortalContext value>{children}</PortalContext>, container ?? document.body);
}
Portal.displayName = 'DialogPortal';

// --- Overlay ----------------------------------------------------------------------------------------------------

function Overlay({ asChild, style, ref, ...props }: DivProps) {
  const ctx = useDialogContext('DialogPrimitive.Overlay');
  const inPortal = React.useContext(PortalContext);
  if (!ctx.modal || (!inPortal && !ctx.open)) return null;
  const Comp = asChild ? Slot : 'div';
  return (
    <Comp
      data-state={ctx.open ? 'open' : 'closed'}
      {...(props as object)}
      ref={ref as React.Ref<never>}
      // The body is `pointer-events: none` while a modal is open; the scrim takes presses back so it can dismiss.
      style={{ pointerEvents: 'auto', ...style }}
    />
  );
}
Overlay.displayName = 'DialogOverlay';

// --- Content ----------------------------------------------------------------------------------------------------

export interface ContentProps extends DivProps {
  /** Runs when the surface opens and focus is about to move in. `preventDefault()` to place focus yourself. */
  onOpenAutoFocus?(event: Event): void;
  /** Runs when the surface closes and focus is about to move back. `preventDefault()` to place focus yourself. */
  onCloseAutoFocus?(event: Event): void;
  onEscapeKeyDown?(event: KeyboardEvent): void;
  onPointerDownOutside?(event: InteractOutsideEvent): void;
  onFocusOutside?(event: InteractOutsideEvent): void;
  onInteractOutside?(event: InteractOutsideEvent): void;
}

function Content(props: ContentProps) {
  const ctx = useDialogContext('DialogPrimitive.Content');
  const inPortal = React.useContext(PortalContext);
  if (!inPortal && !ctx.open) return null;
  return <ContentImpl {...props} />;
}
Content.displayName = 'DialogContent';

function ContentImpl({
  asChild,
  ref,
  style,
  onOpenAutoFocus,
  onCloseAutoFocus,
  onEscapeKeyDown,
  onPointerDownOutside,
  onFocusOutside,
  onInteractOutside,
  onKeyDown,
  onPointerDownCapture,
  onFocusCapture,
  ...props
}: ContentProps) {
  const ctx = useDialogContext('DialogPrimitive.Content');
  const nodeRef = React.useRef<HTMLDivElement | null>(null);
  const composed = useComposedRefs<HTMLDivElement>(ref, nodeRef, ctx.contentRef as React.RefObject<HTMLDivElement | null>);

  // Read during the first render, before anything in this subtree (an `autoFocus` field) can take focus.
  const [previouslyFocused] = React.useState<Element | null>(() =>
    typeof document === 'undefined' ? null : document.activeElement,
  );

  const handlers = useLatest({ onOpenAutoFocus, onCloseAutoFocus, onEscapeKeyDown, onPointerDownOutside, onFocusOutside, onInteractOutside });
  const live = useLatest({ setOpen: ctx.setOpen, modal: ctx.modal, triggerRef: ctx.triggerRef });
  const layerRef = React.useRef<OverlayLayer | null>(null);
  const interactedOutside = React.useRef(false);

  // The layer: Escape, outside presses, and (non-modal) focus leaving.
  React.useEffect(() => {
    const getNode = () => nodeRef.current;
    const dismiss = () => live.current.setOpen(false);
    const interactOutside = (kind: 'pointerDownOutside' | 'focusOutside', original: PointerEvent | FocusEvent) => {
      const target = original.target as Element | null;
      if (!target) return;
      const h = handlers.current;
      const event = dispatchCancelable<InteractOutsideEvent>(
        target,
        `dialog.${kind}`,
        [kind === 'pointerDownOutside' ? h.onPointerDownOutside : h.onFocusOutside, h.onInteractOutside],
        { originalEvent: original },
      );
      if (live.current.modal) {
        // A right-click (or ctrl-click on a Mac) on the page behind a modal is not a request to leave.
        const mouse = original as PointerEvent;
        if (kind === 'pointerDownOutside' && (mouse.button === 2 || (mouse.button === 0 && mouse.ctrlKey))) {
          event.preventDefault();
        }
      } else if (live.current.triggerRef.current?.contains(target)) {
        // Pressing the trigger of an open non-modal surface toggles it; the trigger's own click does the closing.
        event.preventDefault();
      }
      if (event.defaultPrevented) return;
      interactedOutside.current = true;
      dismiss();
    };
    const layer: OverlayLayer = {
      getNode,
      pointerInside: false,
      focusInside: false,
      since: performance.now(),
      escape(event) {
        handlers.current.onEscapeKeyDown?.(event);
        if (event.defaultPrevented) return;
        event.preventDefault();
        dismiss();
      },
      pointerOutside: (event) => interactOutside('pointerDownOutside', event),
      focusOutside: live.current.modal ? undefined : (event) => interactOutside('focusOutside', event),
    };
    layerRef.current = layer;
    const remove = pushLayer(layer);
    return () => {
      layerRef.current = null;
      remove();
    };
  }, [handlers, live]);

  // Modality: scroll lock, inert page, `aria-hidden` on the rest of the document.
  React.useEffect(() => {
    const node = nodeRef.current;
    if (!ctx.modal || !node) return;
    const unlock = lockBody();
    const unhide = hideOutside(node);
    return () => {
      unhide();
      unlock();
    };
  }, [ctx.modal]);

  // Focus: move in on open, trap while modal, and hand it back on close.
  React.useEffect(() => {
    const container = nodeRef.current;
    if (!container) return;
    let lastFocused: HTMLElement | null = null;

    const opened = dispatchCancelable<Event>(container, 'dialog.openAutoFocus', [handlers.current.onOpenAutoFocus]);
    if (!opened.defaultPrevented && !container.contains(document.activeElement)) {
      if (!focusFirstIn(container)) container.focus();
    }

    const trapActive = () => live.current.modal && !!layerRef.current && isTopLayer(layerRef.current);
    const onFocusIn = (event: FocusEvent) => {
      if (!trapActive()) return;
      const target = event.target as HTMLElement | null;
      if (!target) return;
      if (container.contains(target) || isInBranch(target)) lastFocused = target;
      else (lastFocused ?? container).focus();
    };
    const onFocusOut = (event: FocusEvent) => {
      if (!trapActive() || event.relatedTarget !== null) return;
      // Focus went to nowhere (window blur, or the focused node was removed): leave it unless it fell to <body>.
    };
    const observer = new MutationObserver((mutations) => {
      if (!trapActive() || document.activeElement !== document.body) return;
      if (mutations.some((m) => m.removedNodes.length > 0)) container.focus();
    });
    document.addEventListener('focusin', onFocusIn);
    document.addEventListener('focusout', onFocusOut);
    observer.observe(container, { childList: true, subtree: true });

    return () => {
      document.removeEventListener('focusin', onFocusIn);
      document.removeEventListener('focusout', onFocusOut);
      observer.disconnect();
      // After the DOM settles. A React StrictMode re-run leaves the container attached: that is not a close.
      // The handlers and trigger are read when the timer fires, deliberately: the latest props, not the open-time ones.
      /* eslint-disable react-hooks/exhaustive-deps */
      window.setTimeout(() => {
        if (container.isConnected) return;
        const event = dispatchCancelable<Event>(container, 'dialog.closeAutoFocus', [handlers.current.onCloseAutoFocus]);
        if (event.defaultPrevented) return;
        const trigger = live.current.triggerRef.current;
        const target =
          !interactedOutside.current && trigger?.isConnected ? trigger : (previouslyFocused as HTMLElement | null);
        if (target?.isConnected) target.focus({ preventScroll: true });
      }, 0);
      /* eslint-enable react-hooks/exhaustive-deps */
    };
  }, [handlers, live, previouslyFocused]);

  const Comp = asChild ? Slot : 'div';
  return (
    <Comp
      role="dialog"
      id={ctx.contentId}
      aria-describedby={ctx.descriptionId}
      aria-labelledby={ctx.titleId}
      data-state={ctx.open ? 'open' : 'closed'}
      tabIndex={-1}
      {...(props as object)}
      ref={composed as React.Ref<never>}
      style={{ pointerEvents: ctx.modal ? 'auto' : undefined, ...style }}
      onPointerDownCapture={(event: React.PointerEvent<HTMLDivElement>) => {
        onPointerDownCapture?.(event);
        if (layerRef.current) layerRef.current.pointerInside = true;
      }}
      onFocusCapture={(event: React.FocusEvent<HTMLDivElement>) => {
        onFocusCapture?.(event);
        if (layerRef.current) layerRef.current.focusInside = true;
      }}
      onKeyDown={(event: React.KeyboardEvent<HTMLDivElement>) => {
        onKeyDown?.(event);
        if (event.defaultPrevented || event.key !== 'Tab' || event.altKey || event.ctrlKey || event.metaKey) return;
        const container = nodeRef.current;
        if (!container) return;
        const items = tabbablesIn(container);
        const first = items[0];
        const last = items[items.length - 1];
        const active = document.activeElement;
        if (!first || !last) {
          if (active === container) event.preventDefault();
        } else if (!event.shiftKey && active === last) {
          event.preventDefault();
          first.focus();
        } else if (event.shiftKey && (active === first || active === container)) {
          event.preventDefault();
          last.focus();
        }
      }}
    />
  );
}

export { Root, Trigger, Portal, Overlay, Content, Title, Description, Close };
