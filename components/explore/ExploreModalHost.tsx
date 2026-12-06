/**
 * Opens and closes Explore over the page being read (docs/flyover.md, "Explore over any page"). Mounted once with the
 * shell's overlays (`components/site/SiteOverlays.tsx`, itself a lazy chunk), so none of this is on a page's critical
 * path; the modal (`./ExploreModal`: the dialog, the index and its data) is a chunk of its own, fetched on the first
 * `~` or once the page is idle on a connection fit to speculate.
 *
 * `~` (`lib/shortcuts/registry.ts`) asks through `requestExploreModal` (`lib/explore-modal.ts`). Opening writes a
 * history entry for the same page with `?explore` on its address, past the router (the browser's own
 * `History.prototype.pushState`, not the router's patched `window.history.pushState`), so the router never hears of it:
 * the page underneath is not navigated, re-rendered or reloaded. Closing (`~`, Escape, the close button, Back) steps
 * back off that entry, and this host claims that `popstate` through the guard the router file installs ahead of the
 * router's own listener (`lib/explore-pop-guard.ts`), so the router never sees that either. Forward onto the entry
 * opens the modal again. Following a link from the modal steps back first and then navigates, so the history holds the
 * page, then the link, as if the modal had never been there. An address that arrives with `?explore` (a shared link, a
 * reload) drops the param through the router and then opens the modal the same way, so Back closes it there too.
 */
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useRenderedPathname } from '@/components/shell/shell-router-state';
import { SilentErrorBoundary } from '@/components/errors/SilentErrorBoundary';
import { whenIdle } from '@/lib/shared/platform';
import { shouldSpeculate } from '@/lib/network-quality';
import { orFallback } from '@/lib/errors/settle';
import { setExplorePopHandler } from '@/lib/explore-pop-guard';
import {
  EXPLORE_MODAL_EVENT,
  EXPLORE_OPEN_ATTR,
  exploreModalAvailable,
  hasExploreParam,
  isExploreEntry,
  isExplorePath,
  markExploreEntry,
  unmarkExploreEntry,
  withExploreParam,
  withoutExploreParam,
  type ExploreModalRequest,
} from '@/lib/explore-modal';

const loadModal = () => import('./ExploreModal');
/** Made again after a failed load: `lazy` keeps its rejection, and a fresh one lets the next `~` ask again. */
let ExploreModal = lazy(loadModal);

/** How long to wait for the Back that leaves the modal's entry before navigating anyway. */
const BACK_TIMEOUT_MS = 600;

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

export function ExploreModalHost() {
  const router = useRouter();
  const pathname = useRenderedPathname();
  const [open, setOpen] = useState(false);
  // Mounted from the first opening on, so the dialog keeps its exit fade; nothing is fetched before then.
  const [mounted, setMounted] = useState(false);
  const openRef = useRef(false);
  openRef.current = open;
  /** Whether the modal's own entry is the current history entry (ours to step back from). */
  const entryRef = useRef(false);
  /** A navigation to run once the Back off the modal's entry has landed (a link followed from the modal). */
  const afterRef = useRef<(() => void) | null>(null);
  const timerRef = useRef(0);
  /** What had focus when the modal opened: it gets focus back on close, without the page scrolling to it. */
  const openerRef = useRef<HTMLElement | null>(null);
  const noteOpener = () => {
    const active = document.activeElement;
    openerRef.current = active instanceof HTMLElement && active !== document.body ? active : null;
  };

  const settle = useCallback(() => {
    window.clearTimeout(timerRef.current);
    entryRef.current = false;
    const after = afterRef.current;
    afterRef.current = null;
    after?.();
  }, []);

  const show = useCallback(() => {
    if (openRef.current || !exploreModalAvailable()) return;
    if (!entryRef.current) {
      History.prototype.pushState.call(
        window.history,
        markExploreEntry(window.history.state),
        '',
        withExploreParam(here()),
      );
      entryRef.current = true;
    }
    noteOpener();
    openRef.current = true;
    setMounted(true);
    setOpen(true);
  }, []);

  /** Close, stepping back off the modal's entry; then `after`, once the page is in its own entry again. */
  const hide = useCallback(
    (after?: () => void) => {
      openRef.current = false;
      setOpen(false);
      afterRef.current = after ?? null;
      if (!entryRef.current) return settle();
      window.history.back();
      // A Back that never lands (a browser that drops it) must not strand the navigation.
      window.clearTimeout(timerRef.current);
      timerRef.current = window.setTimeout(settle, BACK_TIMEOUT_MS);
    },
    [settle],
  );

  // Requests from `~` (lib/shortcuts/registry.ts) and anything else that asks.
  useEffect(() => {
    const on = (event: Event) => {
      const kind = (event as CustomEvent<ExploreModalRequest>).detail;
      if (kind === 'close' || (kind === 'toggle' && openRef.current)) {
        if (openRef.current) hide();
        return;
      }
      show();
    };
    window.addEventListener(EXPLORE_MODAL_EVENT, on);
    return () => window.removeEventListener(EXPLORE_MODAL_EVENT, on);
  }, [show, hide]);

  // Back and Forward across the modal's entry, claimed before the router's listener can hear them
  // (lib/explore-pop-guard.ts, installed ahead of the router). A step that lands anywhere but the page the router is
  // showing is the router's, untouched.
  useEffect(() => {
    const onPop = (): boolean => {
      const showing = router.history.location.href;
      if (isExploreEntry(window.history.state)) {
        if (!sameAddress(withoutExploreParam(here()), showing)) return false;
        entryRef.current = true;
        if (!openRef.current) {
          noteOpener();
          openRef.current = true;
          setMounted(true);
          setOpen(true);
        }
        return true;
      }
      if (!entryRef.current) return false;
      const ours = sameAddress(here(), showing);
      // Off to another page (a jump of more than one step) is the router's; the modal closes with it.
      if (!ours) afterRef.current = null;
      openRef.current = false;
      setOpen(false);
      settle();
      return ours;
    };
    setExplorePopHandler(onPop);
    return () => setExplorePopHandler(null);
  }, [router, settle]);

  // The guard of `~` reads whether the modal is open from the root.
  useEffect(() => {
    if (!open) return;
    document.documentElement.setAttribute(EXPLORE_OPEN_ATTR, 'open');
    return () => document.documentElement.removeAttribute(EXPLORE_OPEN_ATTR);
  }, [open]);

  // On each page: one the router moved to while the modal was open closes it (its entry stays under the new page), and
  // an address that arrives with `?explore` opens it. The router drops the param first, so its idea of the address is
  // the page's own, then the modal writes its entry on top as `~` does.
  useEffect(() => {
    if (openRef.current) {
      openRef.current = false;
      entryRef.current = false;
      afterRef.current = null;
      setOpen(false);
    }
    if (!hasExploreParam(window.location.search) || isExplorePath(pathname)) return;
    const id = window.setTimeout(() => {
      if (!exploreModalAvailable() || !hasExploreParam(window.location.search)) return;
      router.history.replace(withoutExploreParam(here()), unmarkExploreEntry(window.history.state));
      router.history.flush();
      entryRef.current = false;
      show();
    }, 0);
    return () => window.clearTimeout(id);
  }, [pathname, router, show]);

  // Warm the modal's code once the page is idle, on a connection fit to speculate, so the first `~` has nothing to
  // download. Code only: the index is fetched when the modal opens.
  useEffect(
    () =>
      whenIdle(() => {
        if (shouldSpeculate()) void orFallback(loadModal(), null, { source: 'explore-modal:warm' });
      }, 4000),
    [],
  );

  // A failed load (a stale client after a deploy) or render closes the modal and keeps the page; the next `~` tries again.
  const broke = useCallback(() => {
    ExploreModal = lazy(loadModal);
    setMounted(false);
    if (openRef.current) hide();
  }, [hide]);

  const close = useCallback(() => hide(), [hide]);
  const returnFocus = useCallback(() => {
    const opener = openerRef.current;
    openerRef.current = null;
    if (opener?.isConnected) opener.focus({ preventScroll: true });
  }, []);
  const follow = useCallback((href: string) => hide(() => void router.navigate({ href })), [hide, router]);

  if (!mounted) return null;
  return (
    <SilentErrorBoundary label="explore-modal" onError={broke}>
      <Suspense fallback={null}>
        <ExploreModal open={open} onClose={close} onFollow={follow} onReturnFocus={returnFocus} />
      </Suspense>
    </SilentErrorBoundary>
  );
}
