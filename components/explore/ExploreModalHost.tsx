/**
 * Opens and closes Explore over the page being read (docs/flyover.md, "Explore over any page"). Mounted once with the
 * shell's overlays (`components/site/SiteOverlays.tsx`, itself a lazy chunk), so none of this is on a page's critical
 * path; the modal (`./ExploreModal`: the dialog, the index and its data) is a chunk of its own, fetched on the first
 * `~` or once the page is idle on a connection fit to speculate. Until it lands, the first `~` shows the sheet's own
 * box with a line saying it is opening (`ExploreModalFrame`), so the address and the page never say open over nothing.
 *
 * `~` (`lib/shortcuts/registry.ts`) asks through `requestExploreModal` (`lib/explore-modal.ts`). The history entry,
 * Back and Forward, and an address that came with `?explore` are the controller's (`./explore-modal-controller`); this
 * host gives it the browser's history and the router, and renders what it says.
 */
import { lazy, useCallback, useEffect, useRef, useState, type ComponentType } from 'react';
import { createPortal } from 'react-dom';
import { useRouter, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useRenderedHref, useRenderedPathname } from '@/components/shell/shell-router-state';
import { SilentErrorBoundary } from '@/components/errors/SilentErrorBoundary';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { whenIdle } from '@/lib/shared/platform';
import { shouldSpeculate } from '@/lib/network-quality';
import { orFallback } from '@/lib/errors/settle';
import { setExplorePopHandler } from '@/lib/explore-pop-guard';
import {
  EXPLORE_MODAL_EVENT,
  EXPLORE_OPEN_ATTR,
  exploreModalAvailable,
  type ExploreModalRequest,
} from '@/lib/explore-modal';
import type { ExploreModalProps } from './ExploreModal';
import { createExploreModalController, type ExploreModalController } from './explore-modal-controller';
import './explore-modal-frame.css';

/**
 * The modal once its chunk has arrived, rendered as is: a `lazy` component met for the first time suspends even when
 * its code is in hand, and React then holds the frame up for its 300 ms. An opening before then shows the frame, and
 * the sheet skips its fade when it lands.
 */
let LoadedModal: (typeof import('./ExploreModal'))['default'] | null = null;
const loadModal = () =>
  import('./ExploreModal').then((mod) => {
    LoadedModal = mod.default;
    return mod;
  });
/** Made again after a failed load: `lazy` keeps its rejection, and a fresh one lets the next `~` ask again. */
let LazyModal = lazy(loadModal);

const here = (): string => `${window.location.pathname}${window.location.search}${window.location.hash}`;

/** Two addresses on this origin compare equal however each spells its escapes. */
function sameAddress(a: string, b: string): boolean {
  try {
    const x = new URL(a, window.location.origin);
    const y = new URL(b, window.location.origin);
    return x.pathname === y.pathname && x.search === y.search && x.hash === y.hash;
  } catch {
    return a === b;
  }
}

/**
 * The sheet's box, empty but for a line saying Explore is opening, while the modal's chunk loads: a reader on a slow
 * connection, where the chunk is not fetched ahead, sees the modal open at once. The scrim and Escape close it.
 */
function ExploreModalFrame({
  onClose,
  onReturnFocus,
  isOpen,
}: {
  onClose: () => void;
  onReturnFocus: () => void;
  /** Read on the way out: closed means the reader closed it here; open means the sheet has arrived and has focus. */
  isOpen: () => boolean;
}) {
  const { t } = useTranslation('site');
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('keydown', onKey);
      // Closed before the sheet arrived: focus goes back to the opener. Once it has arrived, the sheet has focus.
      if (!isOpen()) onReturnFocus();
    };
  }, [onClose, onReturnFocus, isOpen]);
  return createPortal(
    <>
      <div className="glass-scrim xm-scrim xm-frame-scrim" aria-hidden="true" onClick={onClose} />
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-busy="true"
        aria-labelledby="xm-frame-status"
        tabIndex={-1}
        className="surface-overlay rounded-site xm xm-frame"
      >
        <p id="xm-frame-status" role="status" className="xm-frame__status t-meta">
          {t('explore-modal-opening', { defaultValue: 'Opening Explore' })}
        </p>
      </div>
    </>,
    document.body,
  );
}

export function ExploreModalHost() {
  const router = useRouter();
  const pathname = useRenderedPathname();
  const href = useRenderedHref();
  // The router settling (pending to idle) is a moment to look too: an opening asked for while it loaded waits for it.
  const routerStatus = useRouterState({ select: (state) => state.status });
  const [open, setOpen] = useState(false);
  // Mounted from the first opening on, so the dialog keeps its exit fade; nothing is fetched before then.
  const [mounted, setMounted] = useState(false);
  /** This opening began before the chunk arrived, in the frame: the sheet replaces it without fading in again. */
  const [instant, setInstant] = useState(false);
  /** What had focus when the modal opened: it gets focus back on close, without the page scrolling to it. */
  const openerRef = useRef<HTMLElement | null>(null);
  const modalRef = useRef<ComponentType<ExploreModalProps> | null>(null);

  const controllerRef = useRef<ExploreModalController | null>(null);
  controllerRef.current ??= createExploreModalController({
    history: {
      state: () => window.history.state,
      href: here,
      // The browser's own methods: the router patches `window.history`'s to hear every entry, and must not hear these.
      push: (state, to) => History.prototype.pushState.call(window.history, state, '', to),
      replace: (state, to) => History.prototype.replaceState.call(window.history, state, '', to),
      back: () => window.history.back(),
    },
    router: {
      showing: () => router.history.location.href,
      pending: () => router.state.status === 'pending',
      navigate: (to, { replace }) => void router.navigate({ href: to, replace }),
    },
    available: () => exploreModalAvailable(),
    sameAddress,
    onChange: (next) => {
      if (next) {
        const active = document.activeElement;
        openerRef.current = active instanceof HTMLElement && active !== document.body ? active : null;
        setMounted(true);
        setInstant(LoadedModal === null);
      } else {
        setInstant(false);
      }
      setOpen(next);
    },
    setTimer: (fn, ms) => {
      const id = window.setTimeout(fn, ms);
      return () => window.clearTimeout(id);
    },
  });
  const controller = controllerRef.current;

  // Requests from `~` (lib/shortcuts/registry.ts) and anything else that asks.
  useEffect(() => {
    const on = (event: Event) => controller.request((event as CustomEvent<ExploreModalRequest>).detail);
    window.addEventListener(EXPLORE_MODAL_EVENT, on);
    return () => window.removeEventListener(EXPLORE_MODAL_EVENT, on);
  }, [controller]);

  // Back and Forward across the modal's entry, claimed before the router's listener can hear them
  // (lib/explore-pop-guard.ts, installed ahead of the router).
  useEffect(() => {
    setExplorePopHandler(controller.onPop);
    return () => setExplorePopHandler(null);
  }, [controller]);

  // The guard of `~` reads whether the modal is open from the root.
  useEffect(() => {
    if (!open) return;
    document.documentElement.setAttribute(EXPLORE_OPEN_ATTR, 'open');
    return () => document.documentElement.removeAttribute(EXPLORE_OPEN_ATTR);
  }, [open]);

  // Each page the router puts on screen, and the first on mounting: a new path closes the modal, and an address that
  // came with `?explore` (taken off by the guard before the router read it) opens it.
  const pathRef = useRef(pathname);
  useEffect(() => {
    const pathChanged = pathRef.current !== pathname;
    pathRef.current = pathname;
    controller.routeSettled(pathChanged);
  }, [controller, pathname, href, routerStatus]);

  // Warm the modal's code once the page is idle, on a connection fit to speculate, so the first `~` has nothing to
  // download. Code only: the index is fetched when the modal opens.
  useEffect(
    () =>
      whenIdle(() => {
        if (shouldSpeculate()) void orFallback(loadModal(), null, { source: 'explore-modal:warm' });
      }, 4000),
    [],
  );

  // A failed load (a stale client after a deploy) or render closes the modal and keeps the page; the next `~` tries
  // again.
  const broke = useCallback(() => {
    LazyModal = lazy(loadModal);
    modalRef.current = null;
    setMounted(false);
    controller.close();
  }, [controller]);

  const close = useCallback(() => controller.request('close'), [controller]);
  const returnFocus = useCallback(() => {
    const opener = openerRef.current;
    openerRef.current = null;
    if (opener?.isConnected) opener.focus({ preventScroll: true });
  }, []);

  const isOpen = useCallback(() => controller.isOpen(), [controller]);

  if (!mounted) return null;
  // Chosen once per mounting: a component that changed type between renders would mount afresh and lose its fade.
  modalRef.current ??= LoadedModal ?? LazyModal;
  const Modal = modalRef.current;
  return (
    <SilentErrorBoundary label="explore-modal" onError={broke}>
      {/* No wrapper: the sheet is portalled, and it replaces the frame in the same box without fading in (`instant`). */}
      <ArrivalSuspense
        wrap={false}
        fallback={open ? <ExploreModalFrame onClose={close} onReturnFocus={returnFocus} isOpen={isOpen} /> : null}
      >
        <Modal open={open} instant={instant} onClose={close} onFollow={controller.follow} onReturnFocus={returnFocus} />
      </ArrivalSuspense>
    </SilentErrorBoundary>
  );
}
