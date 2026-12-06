import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { useRouter } from '@tanstack/react-router';
import { Box, ChevronDown } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { orFallback } from '@/lib/errors/settle';
import { reportClientError } from '@/lib/client-errors';
import { isWorldRoute } from '@/lib/world/where';
import { collectPage, flatScrollTop, type Anchor } from './collect';
import type { World } from './engine';
import { followsOut, SIDEBAR_BOXES, worldStart } from './layer';
import { newOnly, requestMore, whenAllRows } from './more';
import './world.css';

/**
 * three's words when this device has no usable WebGL (2) (`WebGLRenderer`): an expected condition, so the world steps
 * aside or says so without reporting it as an error.
 */
const NO_WEBGL = /Error creating WebGL context|WebGL 1 is not supported/;
export const isNoWebGL = (error: unknown): boolean => error instanceof Error && NO_WEBGL.test(error.message);

interface Props {
  /** Closing was asked for: play the opening backwards, then call `onClosed`. */
  leaving: boolean;
  /**
   * The world opened on arrival, not because the reader asked: a page with nothing to lay out just closes it, and so
   * does a world that cannot start here (`onUnavailable`), with no panel.
   */
  auto: boolean;
  onLeave: () => void;
  /** Back, Escape or `~`: the reader closed the world, so the host reads this page flat. */
  onClosed: () => void;
  /** A link was followed out of the world (or there was nothing to show): close without marking the page. */
  onFollowed: () => void;
  /** A world that opened on arrival could not start (no WebGL, a failed load): close quietly, and open by itself no more. */
  onUnavailable: () => void;
}

/**
 * The world, over the page (docs/world.md): the page read into blocks (`collect.ts`) and laid by `engine.ts` on a
 * bent sheet that scrolling slides along, with a 2D canvas over it for rulers and labels. The layer starts beside the
 * shell's left sidebar (`worldStart`, layer.ts), which stays usable: the page's column and margin behind the world are
 * inert, Escape or Back closes it, and focus returns to where it was. A click on a panel with a link, or on a link in
 * the shell's navigation (`followsOut`), closes the world and follows it. Closing, or following a link, first scrolls
 * the page behind to the place the camera was showing (`flatScrollTop`), so the reader lands there, and browser Back
 * from the link returns there.
 */
export default function WorldOverlay({ leaving, auto, onLeave, onClosed, onFollowed, onUnavailable }: Props) {
  const { t } = useTranslation('feed');
  const router = useRouter();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const inkRef = useRef<HTMLCanvasElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const worldRef = useRef<World | null>(null);
  const backRef = useRef<HTMLButtonElement>(null);
  const [failed, setFailed] = useState(false);
  const [moved, setMoved] = useState(false);
  const closedRef = useRef(onClosed);
  closedRef.current = onClosed;
  const followedRef = useRef(onFollowed);
  followedRef.current = onFollowed;
  const unavailableRef = useRef(onUnavailable);
  unavailableRef.current = onUnavailable;
  /** Scroll the page behind to where the camera is; whether the window moved. */
  const placeRef = useRef<() => boolean>(() => false);
  const [empty, setEmpty] = useState(false);

  // On iOS the layer is absolute at `--world-top` (world.css), not fixed. The page behind does scroll while the world
  // is open when a feed loads more (`requestMore` scrolls to its sentinel) or the world closes (`placeRef`), so the
  // layer follows the window's scroll, set before the frame paints, and stays on screen.
  useLayoutEffect(() => {
    const sync = () => rootRef.current?.style.setProperty('--world-top', `${window.scrollY}px`);
    sync();
    window.addEventListener('scroll', sync, { passive: true });
    return () => window.removeEventListener('scroll', sync);
  }, []);

  // The layer starts at the inline-end edge of the shell's sidebar (world.css `--world-start`), measured before the
  // first frame paints, again once the page's scrollbar has gone (`data-world`), and on every resize: the frame is
  // capped and centred, so the edge moves with the window.
  const fitRef = useRef(() => {});
  useLayoutEffect(() => {
    const fit = () => {
      const boxes = [...document.querySelectorAll(`.site-shell__frame > :is(${SIDEBAR_BOXES})`)].map((el) =>
        el.getBoundingClientRect(),
      );
      const rtl = getComputedStyle(document.documentElement).direction === 'rtl';
      rootRef.current?.style.setProperty('--world-start', `${worldStart(boxes, rtl, window.innerWidth)}px`);
    };
    fitRef.current = fit;
    fit();
    window.addEventListener('resize', fit);
    return () => window.removeEventListener('resize', fit);
  }, []);

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    // The page behind the world is inert, all but the shell's sidebar and the globe's box, which stay beside it.
    const behind = [...document.querySelectorAll(`.site-shell__frame > :not(${SIDEBAR_BOXES})`)];
    for (const el of behind) el.setAttribute('inert', '');
    // Also the signal for the page's windowed lists to render every row (VirtualPostList's `rowMode`).
    document.documentElement.setAttribute('data-world', 'open');
    fitRef.current();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onLeave();
      }
    };
    window.addEventListener('keydown', onKey);
    // A link in the shell's navigation (or the globe) closes the world as a follow: nothing is marked flat, and the
    // next page's arrival rule decides whether it opens there. Focus stays where it went. As the click starts (capture)
    // the flat page goes to the camera's place, as a panel's link does, and a scroll is reported at once so the router
    // keeps that place for Back before it moves. The world closes once the click has been handled (bubble): at once
    // when nothing prevented its default (a plain link, the globe), or when the router starts the navigation a link's
    // handler asked for; a handler that only prevented the default leaves the world open.
    let cancelled = false;
    /** How far down the window the layer starts (below the editions bar; 0 on iOS, where it covers the bar). */
    const layerTop = () => Math.max(0, rootRef.current?.getBoundingClientRect().top ?? 0);
    let navigated = false;
    let shellClickAt = -Infinity;
    const followNav = () => {
      if (navigated || cancelled) return;
      navigated = true;
      followedRef.current();
    };
    const onNavStart = (e: MouseEvent) => {
      if (!followsOut(e)) return;
      shellClickAt = performance.now();
      if (placeRef.current()) document.dispatchEvent(new Event('scroll'));
    };
    const onNavEnd = (e: MouseEvent) => {
      if (performance.now() - shellClickAt > 1000) return;
      if (!e.defaultPrevented) followNav();
    };
    const unNavigate = router.subscribe('onBeforeNavigate', () => {
      if (performance.now() - shellClickAt <= 1000) followNav();
    });
    document.addEventListener('click', onNavStart, true);
    document.addEventListener('click', onNavEnd);

    let startRow = -1;
    /** The camera's page row (`WorldState.row`), -1 until the world is built. */
    let row = -1;
    const column = () => {
      const main = document.querySelector('#main-content') ?? document.querySelector('main');
      return main?.querySelector('[data-slot="site-main-column"]') ?? main;
    };
    // A feed on a world route is read to its end as it loads; elsewhere the page keeps the default length cap.
    const maxLength = isWorldRoute(window.location.pathname) ? Infinity : undefined;
    const seen = new WeakSet<Element>();
    const taken = new Set<string>();
    let count = 0;
    // Every block read, with its element, to find the camera's place on the page again.
    const anchors: Anchor[] = [];
    const read = () => {
      const sources: Element[] = [];
      const got = collectPage(document, { seen, maxLength, sources, layerTop: layerTop() });
      got?.blocks.forEach((b, i) => anchors.push({ y: b.y, h: b.h, el: sources[i] }));
      return got;
    };
    const placeFlat = (): boolean => {
      if (row < 0) return false;
      const col = column();
      const colTop = col ? col.getBoundingClientRect().top + window.scrollY : 0;
      const top = flatScrollTop(row, anchors, colTop, window.innerHeight + layerTop(), (el) =>
        el.isConnected ? el.getBoundingClientRect().top + window.scrollY : null,
      );
      const was = window.scrollY;
      window.scrollTo({ top, behavior: 'instant' });
      return window.scrollY !== was;
    };
    placeRef.current = placeFlat;
    // Near the end the flat page under the world is asked for its next page, one request at a time. A page that is
    // busy is asked again shortly; one with nothing more, or that keeps growing without new posts, ends the asking
    // until the world reopens.
    const abort = new AbortController();
    let asking = false;
    let drained = false;
    let notBefore = 0;
    let busyTicks = 0;
    let emptyTicks = 0;
    const later = (ms: number) => (notBefore = Date.now() + ms);
    /** Read what the page added since the last read into the world; how many new blocks that gave it. */
    const take = (): number => {
      const next = read();
      const blocks = next ? newOnly(next.blocks, taken, count) : [];
      if (!next || !blocks.length) return 0;
      count += blocks.length;
      worldRef.current?.extend(blocks, next.length);
      return blocks.length;
    };
    const askMore = async () => {
      const col = column();
      asking = true;
      try {
        const got = col ? await requestMore(col, undefined, abort.signal) : 'done';
        if (cancelled) return;
        if (got === 'done') {
          // A last page that landed since the last read is still taken in before the asking ends.
          take();
          drained = true;
          return;
        }
        if (got === 'busy') {
          busyTicks++;
          if (busyTicks > 10) drained = true;
          else later(500);
          return;
        }
        busyTicks = 0;
        if (!take()) {
          // It grew but gave the world nothing: wait before pressing again, and give up after a few of these.
          emptyTicks++;
          if (emptyTicks >= 3) drained = true;
          else later(1000);
          return;
        }
        emptyTicks = 0;
      } finally {
        asking = false;
      }
    };
    let following = false;
    /** Removes the pending link's one-shot scroll listener and timer: on close and unmount as well as when it fires. */
    let unfollow = () => {};
    const follow = (href: string) => {
      if (following) return;
      following = true;
      const go = () => {
        if (cancelled) return;
        followedRef.current();
        if (/^\/(?!\/)/.test(href)) void router.navigate({ href });
        else window.location.assign(href);
      };
      if (!placeFlat()) return go();
      // The router's scroll restoration keeps a page's place only once the browser has reported a scroll since its
      // last render, which it does on the next frame: wait for that, so Back from the link returns to this place.
      let timer = 0;
      unfollow = () => {
        window.removeEventListener('scroll', once);
        window.clearTimeout(timer);
      };
      const once = () => {
        unfollow();
        go();
      };
      window.addEventListener('scroll', once, { passive: true });
      timer = window.setTimeout(once, 100);
    };
    // A world that cannot start: the reader who asked for it is told; one that opened by itself steps aside quietly.
    // A thrown error is reported either way, except a device without WebGL, which is expected.
    const fail = (error?: unknown) => {
      if (cancelled) return;
      if (error !== undefined && !isNoWebGL(error)) reportClientError(error, { source: 'world:start' });
      if (!auto) return setFailed(true);
      setEmpty(true);
      unavailableRef.current();
    };
    const start = async () => {
      // The page's windowed lists render every row once the world is open: read the page after they have.
      const col = column();
      if (col) await whenAllRows(col, 1000, abort.signal);
      if (cancelled) return;
      const page = read();
      for (const b of page?.blocks ?? []) if (b.key) taken.add(b.key);
      count = page?.blocks.length ?? 0;
      if (!page && auto) {
        // An auto-opened page with nothing to lay out is not a failure: stay out of the way and mark nothing.
        setEmpty(true);
        followedRef.current();
        return;
      }
      if (!page || !canvasRef.current || !inkRef.current || !rootRef.current) return fail();
      const { createWorld } = await import('./engine');
      if (cancelled || !canvasRef.current || !inkRef.current || !rootRef.current) return;
      row = page.view ?? -1;
      worldRef.current = createWorld({
        canvas: canvasRef.current,
        ink: inkRef.current,
        host: rootRef.current,
        page,
        onLink: follow,
        onState: (s) => {
          row = s.row;
          if (startRow < 0) startRow = s.row;
          if (Math.abs(s.row - startRow) > 40) setMoved(true);
          if (!asking && !drained && Date.now() >= notBefore && s.end - s.row < window.innerHeight) {
            void orFallback(askMore(), undefined, { source: 'world-more' });
          }
        },
      });
      backRef.current?.focus();
    };
    void start().catch((error: unknown) => fail(error ?? new Error('world: start failed')));
    return () => {
      cancelled = true;
      unfollow();
      placeRef.current = () => false;
      abort.abort();
      worldRef.current?.dispose();
      worldRef.current = null;
      window.removeEventListener('keydown', onKey);
      document.removeEventListener('click', onNavStart, true);
      document.removeEventListener('click', onNavEnd);
      unNavigate();
      for (const el of behind) el.removeAttribute('inert');
      document.documentElement.removeAttribute('data-world');
      // Without scrolling: the page is already where the world left it. Not after a link in the sidebar, which has it.
      if (!navigated) before?.focus?.({ preventScroll: true });
    };
    // The world is built once per opening.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!leaving) return;
    if (worldRef.current) {
      // The page behind goes to the camera's place before the opening plays backwards onto it.
      placeRef.current();
      worldRef.current.leave(() => closedRef.current());
    } else closedRef.current();
  }, [leaving]);

  if (empty) return null;
  return createPortal(
    <div
      ref={rootRef}
      className="world"
      role="dialog"
      aria-label={t('world-label', { defaultValue: 'RMH in three dimensions' })}
    >
      <canvas ref={canvasRef} className="world__canvas" aria-hidden="true" />
      <canvas ref={inkRef} className="world__canvas world__ink" aria-hidden="true" />

      {failed ? (
        <div className="world__panel">
          <p className="world__big">{t('world-unavailable', { defaultValue: 'The 3D world could not open here.' })}</p>
          <Button variant="primary" onClick={onClosed}>
            {t('world-close', { defaultValue: 'close' })}
          </Button>
        </div>
      ) : (
        <p className="world__hint" data-hidden={moved || leaving || undefined}>
          <span>{t('world-scroll-hint', { defaultValue: 'Scroll to move along the page' })}</span>
          <ChevronDown aria-hidden />
        </p>
      )}

      <Button ref={backRef} variant="ghost" className="world__back" onClick={onLeave}>
        <Box aria-hidden />
        {t('world-back', { defaultValue: 'Back' })}
      </Button>
    </div>,
    document.body,
  );
}
