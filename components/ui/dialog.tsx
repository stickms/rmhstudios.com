import * as React from 'react';
import * as DialogPrimitive from '@/components/ui/dialog-primitive';
import { X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/lib/utils';
import { useFluidDrag, useFluidDragEnabled } from '@/hooks/useFluidDrag';


import './dialog.css';

/**
 * Fan one element out to several refs. Needed here because the sheet gesture has
 * to measure and translate the content element that `DialogContent` also
 * forwards to its caller.
 */
function mergeRefs<T>(...refs: Array<React.Ref<T> | undefined>): React.RefCallback<T> {
  return (value) => {
    for (const ref of refs) {
      if (typeof ref === 'function') ref(value);
      else if (ref) (ref as React.MutableRefObject<T | null>).current = value;
    }
  };
}

const Dialog = DialogPrimitive.Root;

const DialogTrigger = DialogPrimitive.Trigger;

const DialogPortal = DialogPrimitive.Portal;

const DialogClose = DialogPrimitive.Close;

const DialogOverlay = ({ className, ref, ...props }: React.ComponentPropsWithoutRef<typeof DialogPrimitive.Overlay> & { ref?: React.Ref<React.ElementRef<typeof DialogPrimitive.Overlay>> }) => {
  // Steel S5: the scrim is `--site-bg` at 80% (`.glass-scrim`): no blur. It fades in 160 ms with the dialog (M5).
  return (
    <DialogPrimitive.Overlay
      ref={ref}
      data-slot="dialog-overlay"
      className={cn('glass-scrim fixed inset-0 z-50', className)}
      {...props}
    />
  );
};
DialogOverlay.displayName = DialogPrimitive.Overlay.displayName;

/**
 * How far down the sheet must be *projected* to travel before the gesture counts
 * as "get rid of this" — half its own height, the platform convention.
 */
const SHEET_DISMISS_AT = 0.5;
/** Only phone-width touch sheets get the gesture; see `useFluidDragEnabled`. */
const SHEET_QUERY = '(max-width: 639px) and (pointer: coarse)';
/**
 * Height of the sheet's grab-handle strip, safe area included. The content is
 * padded by exactly this much while the handle shows, so the strip never sits
 * on top of a control: it is `z-10` and swallows the press to start a drag, and
 * a dialog whose header row runs to the top edge (the composer: Post, emoji,
 * GIF) had every one of those buttons covered at its centre on a phone.
 */
const SHEET_HANDLE_H = 'calc(max(0.5rem, env(safe-area-inset-top)) + 1.75rem)';

/**
 * Records what had focus when the dialog opened. It renders (nothing) as a child of the content,
 * so its first render runs after the dialog is told to open and before Radix moves focus inside.
 */
function OpenerCapture({ into }: { into: React.MutableRefObject<HTMLElement | null> }) {
  React.useState(() => {
    const active = typeof document === 'undefined' ? null : document.activeElement;
    into.current = active instanceof HTMLElement && active !== document.body ? active : null;
    return null;
  });
  return null;
}

const DialogContent = ({ className, children, mobileFullscreen = false, overlayClassName, container, hideClose = false, style, onCloseAutoFocus, ref, ...props }: React.ComponentPropsWithoutRef<typeof DialogPrimitive.Content> & {
    /** Let complex dialogs become a safe-area-aware full screen on phones. */
    mobileFullscreen?: boolean;
    /** Override the scrim's stacking position for dialogs above site chrome. */
    overlayClassName?: string;
    /**
     * Portal target; defaults to <body>. A full-screen app or game scopes its palette tokens
     * (`--app-*`, or a game's own) on its root element, so it passes that root here: a dialog
     * portaled to the body would lose them.
     */
    container?: HTMLElement | null;
    /**
     * Drop the corner close button, for a dialog that brings its own way out (a game panel's
     * Leave button) or must not be closable for a while. Escape and a scrim click still close it
     * unless the caller prevents them (`onEscapeKeyDown`, `onInteractOutside`).
     */
    hideClose?: boolean;
  } & { ref?: React.Ref<React.ElementRef<typeof DialogPrimitive.Content>> }
  ) => {
  const openerRef = React.useRef<HTMLElement | null>(null);
  const { t } = useTranslation('c-ui');
  const contentRef = React.useRef<HTMLDivElement | null>(null);
  // On a page of the site the controls in here are the site's (components/ui/liquid.css), though this stands outside it.
  const onSite = !container && typeof document !== 'undefined' && document.querySelector('.site-shell') !== null;
  const overlayRef = React.useRef<HTMLDivElement | null>(null);
  const closeRef = React.useRef<HTMLButtonElement | null>(null);

  /**
   * Drag-to-dismiss, but only where it is a real gesture: a phone-width sheet on
   * a touch device. `mobileFullscreen` dialogs are the ones that present as
   * full-height sheets there, and on iOS a sheet that cannot be pushed away reads
   * as broken. The drag starts on the grab handle only — never on the body —
   * so it can never race the content's own vertical scrolling.
   */
  const sheet = useFluidDragEnabled(SHEET_QUERY) && mobileFullscreen;

  const drag = useFluidDrag({
    disabled: !sheet,
    dimension: () => contentRef.current?.offsetHeight ?? 0,
    min: 0,
    dismissAt: SHEET_DISMISS_AT,
    onUpdate: (y) => {
      const el = contentRef.current;
      if (!el) return;
      // The independent `translate` property, so this composes with the
      // positioning `transform` the class list already owns at every breakpoint.
      el.style.translate = `0 ${y.toFixed(2)}px`;
      // The scrim lightens as the sheet leaves — the backdrop stays coupled to
      // the finger instead of hanging at full strength until the sheet is gone.
      const overlay = overlayRef.current;
      const height = el.offsetHeight || 1;
      if (overlay) overlay.style.opacity = Math.max(0, 1 - (y / height) * 1.1).toFixed(3);
    },
    onDismiss: () => closeRef.current?.click(),
    onSettle: () => {
      // Sprung back: hand both elements to the stylesheet again.
      if (contentRef.current) contentRef.current.style.translate = '';
      if (overlayRef.current) overlayRef.current.style.opacity = '';
    },
  });

  return (
    <DialogPortal container={container ?? undefined}>
      <DialogOverlay ref={overlayRef} className={overlayClassName} />
      <DialogPrimitive.Content
        ref={mergeRefs(ref, contentRef)}
        data-slot="dialog-content"
        data-orbit-scope={onSite || undefined}
        data-mobile-fullscreen={mobileFullscreen || undefined}
        className={cn(
          'surface-overlay fixed left-1/2 top-1/2 z-50 grid max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-lg -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6',
          mobileFullscreen &&
            'inset-0 left-0 top-0 h-dvh max-h-none w-dvw max-w-none translate-x-0 translate-y-0 content-start rounded-none px-4 pb-[max(1rem,env(safe-area-inset-bottom))] pt-[max(1rem,env(safe-area-inset-top))] sm:inset-auto sm:left-1/2 sm:top-1/2 sm:h-auto sm:max-h-[85dvh] sm:w-full sm:max-w-lg sm:-translate-x-1/2 sm:-translate-y-1/2 sm:content-normal sm:rounded-site sm:p-6',
          className,
        )}
        // Inline, so it wins over a caller's `p-0` as well as the default padding.
        style={sheet ? { ...style, paddingTop: SHEET_HANDLE_H } : style}
        // Radix returns focus to its `DialogTrigger`. Most dialogs here are opened by state
        // (`open={...}`) and have none, so closing one dropped focus on <body> and a keyboard
        // user started again from the top of the page. Focus goes back to whatever opened it.
        onCloseAutoFocus={(event) => {
          onCloseAutoFocus?.(event);
          const opener = openerRef.current;
          if (!event.defaultPrevented && opener?.isConnected) {
            event.preventDefault();
            opener.focus();
          }
        }}
        {...props}
      >
        <OpenerCapture into={openerRef} />
        {sheet && (
          // The grab handle. Decorative and pointer-only — the close button below
          // is the accessible, keyboard-operable way out, and this never becomes
          // the only route to dismissal. Inset from both sides so it stops short
          // of the close button, which shares its row.
          <div
            className="absolute inset-x-14 top-0 z-10 flex cursor-grab items-end justify-center pb-2 active:cursor-grabbing"
            aria-hidden
            {...drag.handleProps}
            style={{ ...drag.handleProps.style, height: SHEET_HANDLE_H }}
          >
            <span className="h-1 w-9 rounded-full bg-site-text-muted/45" />
          </div>
        )}
        {children}
        <DialogPrimitive.Close
          ref={closeRef}
          // Hidden rather than unmounted: the sheet gesture dismisses by clicking this button.
          hidden={hideClose}
          className={cn(
            // 44px target centred on the title's first line: p-5 (sm:p-6) + half an 18px
            // line = 29px (33px), so top-2.5 (sm:top-3) puts the centre at 32px (34px).
            'absolute right-3 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle hover:text-site-text disabled:pointer-events-none',
            mobileFullscreen
              ? 'top-[max(0.5rem,env(safe-area-inset-top))] sm:top-3'
              : 'top-2.5 sm:top-3',
            hideClose && 'hidden',
          )}
        >
          <X className="h-4 w-4" aria-hidden />
          <span className="sr-only">{t('close', { defaultValue: 'Close' })}</span>
        </DialogPrimitive.Close>
      </DialogPrimitive.Content>
    </DialogPortal>
  );
};
DialogContent.displayName = DialogPrimitive.Content.displayName;

const DialogHeader = ({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) => (
  <div className={cn('flex flex-col gap-2 pr-11 text-left', className)} {...props} />
);
DialogHeader.displayName = 'DialogHeader';

const DialogFooter = ({ className, ...props }: React.HTMLAttributes<HTMLDivElement>) => (
  <div
    className={cn('flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4', className)}
    {...props}
  />
);
DialogFooter.displayName = 'DialogFooter';

const DialogTitle = ({ className, ref, ...props }: React.ComponentPropsWithoutRef<typeof DialogPrimitive.Title> & { ref?: React.Ref<React.ElementRef<typeof DialogPrimitive.Title>> }) => (
  <DialogPrimitive.Title
    ref={ref}
    className={cn('t-heading', className)}
    {...props}
  />
);
DialogTitle.displayName = DialogPrimitive.Title.displayName;

const DialogDescription = ({ className, ref, ...props }: React.ComponentPropsWithoutRef<typeof DialogPrimitive.Description> & { ref?: React.Ref<React.ElementRef<typeof DialogPrimitive.Description>> }) => (
  <DialogPrimitive.Description
    ref={ref}
    className={cn('text-sm text-site-text-muted', className)}
    {...props}
  />
);
DialogDescription.displayName = DialogPrimitive.Description.displayName;

export {
  Dialog,
  DialogPortal,
  DialogOverlay,
  DialogClose,
  DialogTrigger,
  DialogContent,
  DialogHeader,
  DialogFooter,
  DialogTitle,
  DialogDescription,
};
