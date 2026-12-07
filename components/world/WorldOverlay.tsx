import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { useRouter } from '@tanstack/react-router';
import { Box, ChevronDown } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { orFallback } from '@/lib/errors/settle';
import { whenIdle } from '@/lib/shared/platform';
import { reportClientError } from '@/lib/client-errors';
import { setWorldPostPopHandler } from '@/lib/explore-pop-guard';
import { requestExploreModal } from '@/lib/explore-modal';
import { armableNow, requestWorld, WORLD_EVENT, WORLD_POST_ATTR, type WorldRequest } from '@/lib/world/open';
import { isWorldRoute } from '@/lib/world/where';
import { BEND_RANGE } from './bend';
import { collectPage, flatScrollTop, rebaseRows, type Anchor } from './collect';
import { UNFIT } from './budget';
import { CLAIM_SLOP, TAP_SLOP } from './touch';
import type { World } from './engine';
import { followsOut, keyScroll, SIDEBAR_BOXES, SIDEBAR_SHOWN, wheelDown, worldClear, worldStart } from './layer';
import { newOnly, requestMore, whenAllRows } from './more';
import {
  createPostPanel,
  GHOST_CLICK_MS,
  panelHref,
  postOf,
  removedBy,
  sameAddress,
  swallowNextClick,
  type PostPanel,
} from './post-panel';
import { useFeedStore } from '@/stores/feedStore';
import type { FeedItem } from '@/lib/feed-types';
import type { PostRemoval } from '@/components/feed/RMHarkOverflowMenu';
import { WorldPost } from './WorldPost';
import './world.css';

/**
 * three's words when this device has no usable WebGL (2) (`WebGLRenderer`): an expected condition, so the world steps
 * aside or says so without reporting it as an error.
 */
const NO_WEBGL = /Error creating WebGL context|WebGL 1 is not supported/;
/** No usable WebGL, or a device that cannot carry the world (engine.ts `UNFIT`): expected, so not reported. */
export const isNoWebGL = (error: unknown): boolean =>
  error instanceof Error && (NO_WEBGL.test(error.message) || error.message === UNFIT);

/** The page behind the world, all but the shell's sidebar and the globe's box, which stay beside it. */
const BEHIND = `.site-shell__frame > :not(${SIDEBAR_BOXES})`;

/**
 * Hand the page's scroll to the world (`data-world`, world.css): the scrollbar goes, and where it took room (a classic
 * scrollbar, not an overlay one) its gutter is kept (`data-world-gutter`), so nothing on the page or beside the layer
 * moves by its width. Also the signal for the page's windowed lists to render every row (VirtualPostList's `rowMode`).
 */
function holdScroll(on: boolean): void {
  const root = document.documentElement;
  if (!on) {
    root.removeAttribute('data-world');
    root.removeAttribute('data-world-gutter');
    return;
  }
  if (root.getAttribute('data-world') === 'open') return;
  if (window.innerWidth - root.clientWidth > 0) root.setAttribute('data-world-gutter', '');
  root.setAttribute('data-world', 'open');
}

interface Props {
  /**
   * The page arrived armed (lib/world/where.ts `armsOnArrival`): the world is prepared out of sight and the reader's
   * first scroll down bends the page into it. Arrival itself shows nothing, and a world that cannot start here steps
   * aside quietly (`onUnavailable`), with no panel.
   */
  armed: boolean;
  /** Counts the reader's explicit requests (`?world`, "Open in 3D"); each new one opens the world on the clock. */
  asked: number;
  /** Reduced motion or Globe motion Still: an explicit opening fades in over 150 ms with no bend. */
  still: boolean;
  /** Closing was asked for (Back): play the opening backwards, then call `onClosed`. */
  leaving: boolean;
  onLeave: () => void;
  /** Back: the reader closed the world, so the host reads this page flat. */
  onClosed: () => void;
  /**
   * A link is being followed out of the world: the host keeps this overlay over the next page while it fades out, and
   * arms that page afresh. Nothing is marked flat.
   */
  onFollowStart: () => void;
  /** The world has faded out over the page the link went to: the host lets this overlay go. */
  onFollowed: () => void;
  /** Scrolling brought the world back to flat. It stays prepared, out of sight, for the next scroll down. */
  onFlat: () => void;
  /** An armed world could not start (no WebGL, a failed build): step aside quietly, and arm no more. */
  onUnavailable: () => void;
}

/**
 * The world, over the page (docs/world.md): the page read into blocks (`collect.ts`) and laid by `engine.ts` on a
 * bent sheet that scrolling slides along, with a 2D canvas over it for rulers and labels.
 *
 * It is built out of sight first, in slices while the main thread is idle, and shown only when the reader scrolls down
 * (an armed page: the bend follows the scroll, bend.ts) or asks for it (on the clock). Its first frame is the flat page
 * at that place, and it fades in over the page while the sheet is still flat. Scrolling back up through the bend brings
 * the page back flat at the camera's place and hides the world again, ready for the next scroll down.
 *
 * Shown, the layer starts beside the shell's left sidebar (`worldStart`, layer.ts), which stays usable: the page's
 * column and margin behind the world are inert, Back closes it, and focus returns to where it was. A click on a panel
 * with a link, or on a link in the shell's navigation (`followsOut`), closes the world and follows it. Closing, or
 * following a link, first scrolls the page behind to the place the camera was showing (`flatScrollTop`), so the reader
 * lands there, and browser Back from the link returns there.
 */
export default function WorldOverlay({ armed, asked, still, leaving, onLeave, onClosed, onFollowStart, onFollowed, onFlat, onUnavailable }: Props) {
  const { t } = useTranslation('feed');
  // A touch screen moves along the page by a swipe, not a scroll (the hint's wording).
  const touch = useMediaQuery('(pointer: coarse)');
  const router = useRouter();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const inkRef = useRef<HTMLCanvasElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const worldRef = useRef<World | null>(null);
  const backRef = useRef<HTMLButtonElement>(null);
  const [failed, setFailed] = useState(false);
  const [moved, setMoved] = useState(false);
  const [shown, setShown] = useState(false);
  /** The post open over the world (post-panel.ts), and the tile it was opened from: its link takes focus back. */
  const [post, setPost] = useState<string | null>(null);
  const [tile, setTile] = useState<{ href: string; label: string } | null>(null);
  const [start, setStart] = useState('0px');
  const tileRef = useRef<HTMLAnchorElement>(null);
  const panelRef = useRef<PostPanel | null>(null);
  /** A plain click on a link in the post's panel, and a click on the tile's own link (`openPost`). */
  const panelLinkRef = useRef<(href: string) => void>(() => {});
  const openPostRef = useRef<(href: string, label: string) => boolean>(() => false);
  /** The post in the panel left the reader's view from its menu (`WorldPost`'s `onRemove`). */
  const removeRef = useRef<(why: PostRemoval, post: FeedItem) => void>(() => {});
  const props = useRef({ armed, still, onClosed, onFollowStart, onFollowed, onFlat, onUnavailable });
  props.current = { armed, still, onClosed, onFollowStart, onFollowed, onFlat, onUnavailable };
  /** Scroll the page behind to where the camera is; whether the window moved. */
  const placeRef = useRef<() => boolean>(() => false);
  /** Open on the clock now, or as soon as the world is built. */
  const openRef = useRef<() => void>(() => {});
  const leavingRef = useRef(leaving);
  leavingRef.current = leaving;

  // On iOS the layer is absolute at `--world-top` (world.css), not fixed. The page behind does scroll while the world
  // is shown when a feed loads more (`requestMore` scrolls to its sentinel) or the world closes (`placeRef`), so the
  // layer follows the window's scroll, set before the frame paints, and stays on screen.
  // The editions bar may stand over the layer's top there (it scrolls with the page on iOS): Back and the hint keep
  // clear of it (`--world-clear`). Only there, and every rect is read before anything is written, so a scroll forces
  // no layout.
  useLayoutEffect(() => {
    const sync = () => {
      const root = rootRef.current;
      if (!root || !document.documentElement.classList.contains('ios-webkit')) return;
      const y = window.scrollY;
      const bar = document.querySelector('.ed-bar')?.getBoundingClientRect();
      const was = parseFloat(root.style.getPropertyValue('--world-top')) || 0;
      const over = worldClear(root.getBoundingClientRect().top, was, y, bar && bar.height > 0 ? bar.bottom : NaN);
      root.style.setProperty('--world-top', `${y}px`);
      root.style.setProperty('--world-clear', `${over}px`);
    };
    sync();
    window.addEventListener('scroll', sync, { passive: true });
    return () => window.removeEventListener('scroll', sync);
  }, []);

  // The layer starts at the inline-end edge of the shell's sidebar (world.css `--world-start`), measured before the
  // first frame paints, again when the world is shown, and on every resize: the frame is capped and centred, so the
  // edge moves with the window.
  const fitRef = useRef(() => {});
  useLayoutEffect(() => {
    const fit = () => {
      // A phone or a tablet held upright has no sidebar (the shell's one column): the layer is the window's full width.
      const boxes = window.matchMedia(SIDEBAR_SHOWN).matches
        ? [...document.querySelectorAll(`.site-shell__frame > :is(${SIDEBAR_BOXES})`)].map((el) => el.getBoundingClientRect())
        : [];
      const rtl = getComputedStyle(document.documentElement).direction === 'rtl';
      const at = `${worldStart(boxes, rtl, window.innerWidth)}px`;
      rootRef.current?.style.setProperty('--world-start', at);
      setStart(at);
    };
    fitRef.current = fit;
    fit();
    window.addEventListener('resize', fit);
    return () => window.removeEventListener('resize', fit);
  }, []);

  useEffect(() => {
    let cancelled = false;
    let before: HTMLElement | null = null;
    let behind: Element[] = [];
    /** Shown over the page: from the takeover (or an opening) until it is flat again or closed. */
    let live = false;
    /** Built and ready to be shown. */
    let ready = false;
    let openWanted = false;
    const layerTop = () => Math.max(0, rootRef.current?.getBoundingClientRect().top ?? 0);
    const column = () => {
      const main = document.querySelector('#main-content') ?? document.querySelector('main');
      return main?.querySelector('[data-slot="site-main-column"]') ?? main;
    };
    // A feed on a world route is read to its end as it loads; elsewhere the page keeps the default length cap.
    const maxLength = isWorldRoute(window.location.pathname) ? Infinity : undefined;

    // What one build of the world read from the page: every block with its element (to find the camera's place on
    // the page again), the posts it holds, and the column's height then (a page that changes under an armed world is
    // read again).
    let seen = new WeakSet<Element>();
    // The path's seed for this visit (path.ts): in memory only, so no two visits wander alike.
    const seed = crypto.getRandomValues(new Uint32Array(1))[0];
    let taken = new Set<string>();
    let anchors: Anchor[] = [];
    let count = 0;
    /** The column's height when the world last read the page: a page that changes under an armed world is read again. */
    let builtHeight = -1;
    const columnHeight = () => column()?.getBoundingClientRect().height ?? -1;
    /**
     * An armed page is read as it is, its windowed lists' rows at the places the lists gave them, those above the window
     * only estimated. Shown, the lists lay every row out at its real height (VirtualPostList `rowMode`), and the rows
     * the world read move by `shift` (`settleRows`): the world keeps its rows, so a row read later is the page's less
     * `shift`, and one above `listTop`, the first list row the armed read held, is left out (`rebaseRows`).
     */
    let shift = 0;
    let listTop = -Infinity;
    const read = () => {
      const sources: Element[] = [];
      const got = collectPage(document, { seen, maxLength, sources, layerTop: layerTop() });
      if (!got) return got;
      const page = rebaseRows(got, sources, shift, listTop);
      page.blocks.forEach((b, i) => anchors.push({ y: b.y, h: b.h, el: sources[i] }));
      return page.blocks.length ? page : null;
    };
    /** The camera's page row (`WorldState.row`), -1 until the world is shown. */
    let row = -1;
    let startRow = -1;
    /** The page row at the layer's middle for the window's scroll now: `collectPage`'s `view`. */
    const viewNow = () => {
      const col = column();
      const colTop = col ? col.getBoundingClientRect().top + window.scrollY : 0;
      return window.scrollY + (window.innerHeight + layerTop()) / 2 - colTop - shift;
    };
    /** `relaid`: the page was laid out again since it was read (the window turned), so the place within a post is kept as a share of it. */
    const placeFlat = (relaid = false): boolean => {
      if (row < 0) return false;
      const col = column();
      const colTop = (col ? col.getBoundingClientRect().top + window.scrollY : 0) + shift;
      const top = flatScrollTop(
        row,
        anchors,
        colTop,
        window.innerHeight + layerTop(),
        (el) => (el.isConnected ? el.getBoundingClientRect().top + window.scrollY : null),
        relaid ? (el) => el.getBoundingClientRect().height : undefined,
      );
      const was = window.scrollY;
      window.scrollTo({ top, behavior: 'instant' });
      return window.scrollY !== was;
    };
    placeRef.current = placeFlat;

    // ---- Shown and hidden ----------------------------------------------------------------------------------------
    // Shown: the page behind is inert, the world holds the page's scroll (`holdScroll`), and focus goes to Back.
    // Hidden again: all of it undone, and focus back where it was, without scrolling.
    /** `ring`: whether Back shows its focus ring (taken by a key), not for the wheel or a finger; unset, the browser decides. */
    const showLayer = (ring?: boolean) => {
      live = true;
      syncMoves();
      before = document.activeElement as HTMLElement | null;
      behind = [...document.querySelectorAll(BEHIND)];
      for (const el of behind) el.setAttribute('inert', '');
      holdScroll(true);
      rootRef.current?.setAttribute('data-shown', '');
      fitRef.current();
      setShown(true);
      backRef.current?.focus({ preventScroll: true, ...(ring === undefined ? {} : { focusVisible: ring }) });
    };
    /** Until when a change of the column's height is the windowed lists going back to their window, not the page's. */
    let rebaseUntil = 0;
    const hideLayer = (restoreFocus: boolean) => {
      if (!live) return;
      // A post open over the world goes with it (the GPU's context lost): its entries are stepped back off.
      if (panel.current()) panel.close();
      live = false;
      syncMoves();
      row = -1;
      startRow = -1;
      settling = null;
      // A request for more stops with the world (`requestMore`'s observer and timers go with it).
      abort.abort();
      abort = new AbortController();
      rebaseUntil = performance.now() + 1000;
      rootRef.current?.removeAttribute('data-shown');
      for (const el of behind) el.removeAttribute('inert');
      behind = [];
      holdScroll(false);
      setShown(false);
      setMoved(false);
      if (restoreFocus) before?.focus?.({ preventScroll: true });
    };

    // ---- Loading more ------------------------------------------------------------------------------------------
    // Near the end the flat page under the world is asked for its next page, one request at a time. A page that is
    // busy is asked again shortly; one with nothing more, or that keeps growing without new posts, ends the asking
    // until the world is shown again.
    let abort = new AbortController();
    let asking = false;
    let drained = false;
    let notBefore = 0;
    let busyTicks = 0;
    let emptyTicks = 0;
    const later = (ms: number) => (notBefore = Date.now() + ms);
    /** Read what the page added since the last read into the world; how many new blocks that gave it. */
    const take = (): number => {
      const next = read();
      // The world holds the page as it is now: a scroll back to flat after a load-more is no change to read again.
      builtHeight = columnHeight();
      const blocks = next ? newOnly(next.blocks, taken, count) : [];
      if (!next || !blocks.length) return 0;
      count += blocks.length;
      worldRef.current?.extend(blocks, next.length);
      return blocks.length;
    };
    const askMore = async () => {
      const col = column();
      const { signal } = abort;
      asking = true;
      try {
        const got = col ? await requestMore(col, undefined, signal) : 'done';
        // Hidden (scrolled back to flat) or closed meanwhile: nothing more is taken.
        if (cancelled || signal.aborted) return;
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
    const resetMore = () => {
      abort.abort();
      abort = new AbortController();
      asking = drained = false;
      notBefore = busyTicks = emptyTicks = 0;
    };

    // ---- Following a link --------------------------------------------------------------------------------------
    // The page the link goes to comes in under the world, which fades out over it (`depart`) as the clicked tile lifts
    // toward the camera; the host keeps this overlay until then.
    const handOver = () => {
      // Focus stays with the page the link went to.
      navigated = true;
      props.current.onFollowStart();
      const world = worldRef.current;
      if (world && live) world.depart(() => !cancelled && props.current.onFollowed());
      else props.current.onFollowed();
    };
    let following = false;
    /** Removes the pending link's one-shot scroll listener and timer: on close and unmount as well as when it fires. */
    let unfollow = () => {};
    /** Follow `href` out of the world; `replace` the entry on screen (a post's entry whose Back never landed). */
    const follow = (href: string, replace = false) => {
      if (following) return;
      following = true;
      const go = () => {
        if (cancelled) return;
        handOver();
        if (/^\/(?!\/)/.test(href)) void router.navigate({ href, replace });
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

    // A link in the shell's navigation (or the globe) closes the world as a follow: nothing is marked flat, and the
    // next page's arrival rule decides whether it arms there. Focus stays where it went. As the click starts (capture)
    // the flat page goes to the camera's place, as a panel's link does, and a scroll is reported at once so the router
    // keeps that place for Back before it moves. The world closes once the click has been handled (bubble): at once
    // when nothing prevented its default (a plain link, the globe), or when the router starts the navigation a link's
    // handler asked for; a handler that only prevented the default leaves the world open.
    let navigated = false;
    let shellClickAt = -Infinity;
    const followNav = () => {
      if (navigated || cancelled) return;
      handOver();
    };
    const onNavStart = (e: MouseEvent) => {
      if (!live || !followsOut(e)) return;
      shellClickAt = performance.now();
      if (placeFlat()) document.dispatchEvent(new Event('scroll'));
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

    // ---- A post over the world (post-panel.ts, WorldPost.tsx) ----------------------------------------------------
    // A tile's post opens in a panel over the world, on the post's own address, instead of leaving the world. The world
    // holds still under it (`hold`): no input reaches it, nothing on it moves, its loop stops once the tile has lifted,
    // and it is found exactly where it was when the post closes. Any other link leaves the world, as from a tile.
    /** The panel is closing to follow a link to another page out of the world: its tile stays lifted as the world fades. */
    let exiting = false;
    /** The window turned while a post was open: the world is laid again for it once the post closes. */
    let turnWaiting = false;
    const startTimer = (fn: () => void, ms: number) => {
      const id = window.setTimeout(fn, ms);
      return () => window.clearTimeout(id);
    };
    const panel = createPostPanel({
      history: {
        state: () => window.history.state,
        href: () => `${window.location.pathname}${window.location.search}${window.location.hash}`,
        // The browser's own method: the router patches `window.history`'s to hear every entry, and must not hear these.
        push: (state, to) => History.prototype.pushState.call(window.history, state, '', to),
        go: (delta) => window.history.go(delta),
      },
      showing: () => router.history.location.href,
      available: () => live && !navigated && !following && !leavingRef.current && worldRef.current !== null,
      sameAddress: (a, b) => sameAddress(a, b, window.location.origin),
      onChange: (href) => {
        if (href) {
          document.documentElement.setAttribute(WORLD_POST_ATTR, 'open');
          worldRef.current?.hold();
        } else {
          document.documentElement.removeAttribute(WORLD_POST_ATTR);
          if (!exiting) worldRef.current?.unhold();
        }
        setPost(href);
        if (!href && turnWaiting) {
          turnWaiting = false;
          onTurn();
        }
      },
      setTimer: startTimer,
    });
    panelRef.current = panel;
    const releasePop = setWorldPostPopHandler(panel.onPop);
    /** A tile's post, or the tile's own link: open it over the world. False when it cannot open there (not a post). */
    const openPost = (href: string, label: string): boolean => {
      if (!postOf(href)) return false;
      setTile({ href, label });
      panel.show(href);
      return panel.current() === href;
    };
    openPostRef.current = openPost;
    // A link inside the panel: another post replaces the one on show (Back steps back to it); anything else closes the
    // panel, stepping back off its entries, then leaves the world as a tile's link does.
    panelLinkRef.current = (href) => {
      if (sameAddress(href, panel.current() ?? '', window.location.origin)) return;
      if (postOf(href)) return panel.show(href);
      exiting = true;
      panel.close((stillOnEntry) => {
        exiting = false;
        follow(href, stillOnEntry);
      });
    };
    // Deleted, or its author blocked or muted, from the post's menu: the panel closes off every entry (no page is
    // navigated to), then the feed under the world loses the post or the author's posts, and so does the world.
    removeRef.current = (why, post) => {
      const gone = removedBy(why, post);
      panel.close(() => {
        useFeedStore.getState().removeWhere(gone.item);
        worldRef.current?.drop(gone.tile);
      });
    };
    // A navigation the panel did not make while a post is open (a toast's link): the panel lets go where it is.
    const unPanelNav = router.subscribe('onBeforeNavigate', () => {
      if (panel.current()) panel.reset();
    });
    // `~` over a post (lib/shortcuts/registry.ts): the post closes, and once its entries are stepped back off the world
    // yields and Explore opens over the page, as `~` over the world does.
    const onRequest = (e: Event) => {
      if ((e as CustomEvent<WorldRequest>).detail !== 'explore') return;
      const toExplore = () => {
        requestWorld('yield');
        requestExploreModal('open');
      };
      if (!panel.current()) return toExplore();
      // The tile settles back as the world closes for Explore.
      panel.close(toExplore);
    };
    window.addEventListener(WORLD_EVENT, onRequest);

    // ---- Building ----------------------------------------------------------------------------------------------
    // A world that cannot start: the reader who asked for it is told; an armed one steps aside quietly. A thrown
    // error is reported either way, except a device without WebGL, which is expected.
    const fail = (error?: unknown) => {
      if (cancelled) return;
      if (error !== undefined && !isNoWebGL(error)) reportClientError(error, { source: 'world:start' });
      if (openWanted || !props.current.armed) {
        rootRef.current?.setAttribute('data-shown', '');
        return setFailed(true);
      }
      props.current.onUnavailable();
    };
    let building = false;
    /** The page changed while the world was being built: build it again once this build is done. */
    let stale = false;
    /** The window's width changed while the world was being built: build it again first, even to open it. */
    let staleWidth = false;
    /** The GPU's context is lost: nothing is built until it is restored (`onRestored` builds then). */
    let lost = false;
    const build = async () => {
      if (lost) return;
      building = true;
      stale = false;
      staleWidth = false;
      ready = false;
      syncMoves();
      worldRef.current?.dispose();
      worldRef.current = null;
      seen = new WeakSet();
      taken = new Set();
      anchors = [];
      shift = 0;
      listTop = -Infinity;
      // The page's windowed lists render every row while the world is shown: an explicit opening reads the page after
      // they have, so the world has the whole feed. An armed page is read as it is; the rows it did not hold reach the
      // world once it is shown (`take`, below).
      const col = column();
      if (!props.current.armed && col) {
        holdScroll(true);
        await whenAllRows(col, 1000, abort.signal);
      }
      if (cancelled) return;
      const page = read();
      builtHeight = columnHeight();
      // The first row of a windowed list the read held: rows above it were not on the page (`rebaseRows`).
      for (const a of anchors) if (a.el.closest('[data-windowed]')) listTop = listTop === -Infinity ? a.y : Math.min(listTop, a.y);
      for (const b of page?.blocks ?? []) if (b.key) taken.add(b.key);
      count = page?.blocks.length ?? 0;
      if (!page) {
        building = false;
        // Nothing to lay out yet: an armed page waits for its column to change (a feed still loading), an explicit
        // opening says so.
        if (openWanted || !props.current.armed) fail();
        return;
      }
      if (!canvasRef.current || !inkRef.current || !rootRef.current) return fail();
      const { createWorld, measureWorld, worldContext, worldRenderer } = await import('./engine');
      // Reading the page, making the GPU's context, making the renderer, reading the theme and the layer's size, and
      // laying the world are each a few tens of milliseconds (more on a phone): each in a task of its own.
      const idle = () => new Promise<void>((resolve) => whenIdle(resolve, props.current.armed ? 1000 : 100));
      // Between the steps: unmounted, or the context lost (`onCtxLost`; the build starts again once it is restored).
      const gone = () => {
        if (lost) building = false;
        return cancelled || lost || !canvasRef.current || !inkRef.current || !rootRef.current;
      };
      await idle();
      if (gone() || !canvasRef.current) return;
      const context = worldContext(canvasRef.current);
      await idle();
      if (gone() || !canvasRef.current) return;
      const renderer = worldRenderer(canvasRef.current, context);
      await idle();
      if (gone() || !canvasRef.current || !rootRef.current) {
        renderer.dispose();
        return;
      }
      const look = measureWorld(canvasRef.current, rootRef.current);
      await idle();
      if (gone() || !canvasRef.current || !inkRef.current || !rootRef.current) {
        renderer.dispose();
        return;
      }
      const world = createWorld({
        renderer,
        look,
        canvas: canvasRef.current,
        ink: inkRef.current,
        host: rootRef.current,
        seed,
        page,
        onLink: (href, title, pointerType) => {
          if (!openPost(href, title)) return follow(href);
          // The click a browser sends after a touch or a pen's tap would land on the panel the tap just opened.
          if (pointerType !== 'mouse') swallowNextClick(window, GHOST_CLICK_MS, startTimer);
        },
        onFrame: () => settling?.() ?? false,
        columnLeft: () => {
          const col = column();
          const cv = canvasRef.current;
          return col && cv ? col.getBoundingClientRect().left - cv.getBoundingClientRect().left : NaN;
        },
        onNearFlat: (r) => {
          row = r;
          placeFlat();
        },
        onFlat: (r) => {
          row = r;
          placeFlat();
          hideLayer(true);
          props.current.onFlat();
        },
        onLost: (r) => {
          // The GPU's context was lost: the flat page comes back at the camera's place, quietly, and nothing is armed
          // or built until the context is restored and the world built again.
          ready = false;
          lost = true;
          syncMoves();
          if (r < 0 || !live || navigated) return;
          row = r;
          placeFlat();
          hideLayer(true);
          props.current.onFlat();
        },
        onState: (s) => {
          row = s.row;
          if (startRow < 0) startRow = s.row;
          if (Math.abs(s.row - startRow) > 40) setMoved(true);
          if (!asking && !drained && !panel.current() && Date.now() >= notBefore && s.end - s.row < window.innerHeight) {
            void orFallback(askMore(), undefined, { source: 'world-more' });
          }
        },
      });
      worldRef.current = world;
      await world.ready;
      if (cancelled || worldRef.current !== world) return;
      building = false;
      // Lost while it was being built: built again once the context is restored.
      if (lost) return;
      // A page that changed while it was being built (a feed's first page, pictures) is read again before it is shown;
      // one laid for another width, even when it is wanted open.
      if (staleWidth || (stale && props.current.armed && !openWanted)) return rebuild();
      ready = true;
      syncMoves();
      if (openWanted) openRef.current();
    };
    // The GPU's context, for the whole mount, not only while a world holds it (its own listeners go with it, and a
    // rebuild makes the next one a few steps later): lost, the browser is asked to restore it, and nothing is built until
    // it has been; restored, the world is built again.
    const onCtxLost = (ev: Event) => {
      ev.preventDefault();
      lost = true;
      ready = false;
      syncMoves();
    };
    const onCtxRestored = () => {
      if (!lost) return;
      lost = false;
      if (live || cancelled) return;
      if (building) {
        stale = true;
        return;
      }
      void build().catch((error: unknown) => fail(error ?? new Error('world: build failed')));
    };
    const ctxCanvas = canvasRef.current;
    ctxCanvas?.addEventListener('webglcontextlost', onCtxLost);
    ctxCanvas?.addEventListener('webglcontextrestored', onCtxRestored);
    const rebuild = (widthChanged = false) => {
      if (cancelled || live) return;
      if (building) {
        stale = true;
        staleWidth ||= widthChanged;
        return;
      }
      if (lost) return;
      void build().catch((error: unknown) => fail(error ?? new Error('world: build failed')));
    };

    /**
     * Shown, the page's windowed lists lay every row out (VirtualPostList `rowMode`), a frame or so later. Once they
     * have (or after a second), before that frame paints: the window is scrolled by how far the row under the reader
     * moved, so the flat page under the still see-through layer does not jump, the move is kept as `shift`, and the rows
     * the armed read did not hold are taken in where the world has the rest.
     */
    let settling: (() => boolean) | null = null;
    const settleRows = (pin: { el: Element; top: number; rel: number } | null) => {
      const until = performance.now() + 1000;
      settling = () => {
        const col = column();
        if (col?.querySelector('[data-windowed]') && performance.now() < until) return true;
        settling = null;
        if (pin?.el.isConnected && col) {
          const top = pin.el.getBoundingClientRect().top;
          const rel = top - col.getBoundingClientRect().top;
          if (Math.abs(top - pin.top) >= 0.5) window.scrollTo({ top: window.scrollY + top - pin.top, behavior: 'instant' });
          // Whole pixels, as the page's rows are read, so rebased rows keep their gaps exactly.
          shift += Math.round(rel - pin.rel);
        }
        take();
        return false;
      };
    };
    /** The row of a windowed list nearest the reader's place, and where it is now: the one `settleRows` holds still. */
    const pinNear = (view: number): { el: Element; top: number; rel: number } | null => {
      const col = column();
      if (!col?.querySelector('[data-windowed]')) return null;
      let best: Anchor | null = null;
      for (const a of anchors) {
        if (!a.el.isConnected || !a.el.closest('[data-windowed]')) continue;
        if (!best || Math.abs(a.y + a.h / 2 - view) < Math.abs(best.y + best.h / 2 - view)) best = a;
      }
      if (!best) return null;
      const top = best.el.getBoundingClientRect().top;
      return { el: best.el, top, rel: top - col.getBoundingClientRect().top };
    };

    /** Show the world at the window's place now: in step with the reader's scroll, or on the clock. */
    const show = (how: 'scroll' | 'clock', ring?: boolean): boolean => {
      const world = worldRef.current;
      if (!world || !ready || live || leavingRef.current) return false;
      // An armed page that changed since it was read (and has not settled for its rebuild yet): read it again first, and
      // let this scroll move the flat page.
      if (props.current.armed && !openWanted && Math.abs(columnHeight() - builtHeight) > 1) {
        rebuild();
        return false;
      }
      const view = viewNow();
      const ok = how === 'clock' ? world.open(view, props.current.still) : world.take(view);
      if (!ok) {
        // The rows the bend would show from here were let go (a long read earlier): build the world again.
        rebuild();
        return false;
      }
      row = view;
      resetMore();
      const pin = pinNear(view);
      // A text selection on the flat page (a long-press) does not stay behind the world, nor come back after it.
      if (how === 'scroll') window.getSelection()?.removeAllRanges();
      showLayer(ring);
      // Rows the armed read did not hold (a windowed list renders them all now) reach the world once laid out.
      settleRows(pin);
      return true;
    };
    openRef.current = () => {
      openWanted = true;
      if (show('clock')) openWanted = false;
    };

    // ---- An armed page: the reader's first scroll down bends it ----------------------------------------------------
    // The wheel, the keys that scroll, a touch moving the page down, or the scrollbar, on the page itself (never in a
    // field, a dialog, a menu, or a box that scrolls on its own): the world is shown at the window's place and the
    // scroll goes to its bend. Up, and anything else, scrolls the flat page as ever.
    const onPage = (target: EventTarget | null): boolean => {
      if (document.querySelector('[aria-modal="true"], [data-scroll-locked]')) return false;
      const el = target instanceof Element ? target : null;
      if (!el || el === document.documentElement || el === document.body) return true;
      if (!el.closest(BEHIND) || el.closest('[role="dialog"], [role="menu"], [role="listbox"]')) return false;
      for (let n: Element | null = el; n && n !== document.body; n = n.parentElement) {
        const oy = getComputedStyle(n).overflowY;
        if ((oy === 'auto' || oy === 'scroll') && n.scrollHeight > n.clientHeight + 1) return false;
      }
      return true;
    };
    // Asked at each first scroll: motion can change while the page stays armed (`armableNow`). A page the reader has
    // pinch-zoomed scrolls (and pans) natively: the world, the size of the layout viewport, would show a magnified part.
    const armedNow = () =>
      props.current.armed && ready && !live && !leavingRef.current && armableNow() && (window.visualViewport?.scale ?? 1) <= 1.01;
    const height = () => rootRef.current?.clientHeight || window.innerHeight;
    const onWheel = (ev: WheelEvent) => {
      if (!armedNow()) return;
      const d = wheelDown(ev, height());
      if (!d || !onPage(ev.target) || !show('scroll', false)) return;
      ev.preventDefault();
      worldRef.current?.scroll(d, ev.deltaMode === 0 && Math.abs(ev.deltaY) < 50);
    };
    const onKey = (ev: KeyboardEvent) => {
      if (!armedNow()) return;
      const d = keyScroll(ev, height(), BEND_RANGE);
      if (!d || !onPage(ev.target) || !show('scroll', true)) return;
      ev.preventDefault();
      worldRef.current?.scroll(d, false);
    };
    // A touch (touch.ts). The page scrolls natively until the bend starts: on an armed page a gesture is undecided until
    // the finger has gone TAP_SLOP from where it went down (a tap's jitter never takes over; one heading up the screen is
    // held from CLAIM_SLOP so the browser does not start scrolling first), and then the finger moving the page down (up
    // the screen) takes it over, the rest of the gesture driving the bend in step through the same
    // track and spring as the wheel. Shown, every one-finger gesture that starts on the layer is the world's once it has
    // gone TAP_SLOP (a tap does not nudge it), and any new touch, a second finger's too, catches a fling at once. Its
    // release flings on (`release`); a cancelled one does not. A second finger never takes over and drops the gesture (a
    // pinch: the browser zooms the flat page as ever; over the world, `touch-action: none` makes it a no-op). Once the
    // world has handed back to the flat page mid-gesture, the rest of the gesture scrolls the flat page by hand, so the
    // finger never loses the page and nothing jumps. The move listener, the only one not passive, is on only while the
    // world is shown or an armed page is ready to take a touch (not while the world is being built), and it calls
    // `preventDefault` only where the event can be cancelled.
    let touch: { x0: number; y0: number; x: number; y: number; mine: boolean | null; going: boolean; claim: boolean | null } | null = null;
    const inLayer = (target: EventTarget | null) => target instanceof Node && !!rootRef.current?.contains(target);
    const onTouchStart = (ev: TouchEvent) => {
      // A post open over the world takes every touch: none reaches the world.
      if (panel.current()) {
        touch = null;
        return;
      }
      if (live) worldRef.current?.grab();
      const t0 = ev.touches[0];
      if (ev.touches.length !== 1 || !t0) {
        if (touch?.mine && live) worldRef.current?.release(ev.timeStamp, true);
        touch = null;
        return;
      }
      const { clientX: x, clientY: y } = t0;
      touch = { x0: x, y0: y, x, y, mine: live ? inLayer(ev.target) : null, going: false, claim: null };
    };
    const onTouchMove = (ev: TouchEvent) => {
      const t0 = ev.touches[0];
      if (!touch || !t0 || ev.touches.length !== 1) return;
      const far = Math.hypot(t0.clientX - touch.x0, t0.clientY - touch.y0);
      if (!touch.going) {
        const up = touch.y0 - t0.clientY;
        const across = Math.abs(touch.x0 - t0.clientX);
        // An armed page claims a touch that starts up the screen once it has gone CLAIM_SLOP, under any browser's own
        // scroll slop: from then its moves are cancelled, so the browser never starts a scroll of its own (after which
        // no move could be cancelled), and nothing is shown yet. A tap is never claimed for long: it ends under
        // TAP_SLOP, and a cancelled move does not stop its click.
        if (touch.mine === null && touch.claim === null && far >= CLAIM_SLOP) touch.claim = up > across && armedNow() && onPage(ev.target);
        if (far < TAP_SLOP) {
          if ((touch.mine || touch.claim) && ev.cancelable) ev.preventDefault();
          return;
        }
        touch.going = true;
        if (touch.mine === null) touch.mine = !!touch.claim && up > across && ev.cancelable && armedNow() && show('scroll', false);
      }
      const dy = touch.y - t0.clientY;
      touch.x = t0.clientX;
      touch.y = t0.clientY;
      if (!touch.mine) return;
      if (ev.cancelable) ev.preventDefault();
      if (live) worldRef.current?.drag(dy, ev.timeStamp);
      else window.scrollBy({ top: dy, behavior: 'instant' });
    };
    const onTouchEnd = (ev: TouchEvent) => {
      const mine = touch?.mine;
      touch = null;
      if (panel.current()) return;
      // Every touch on a shown world was grabbed: it lets go, and only a gesture it owned and lifted flings on.
      if (live) worldRef.current?.release(ev.timeStamp, !mine || ev.type === 'touchcancel');
    };
    let movesOn = false;
    /** The move listener is on only while the world is shown or an armed page is ready to take a touch over. */
    const syncMoves = () => {
      const on = live || (props.current.armed && ready);
      if (on === movesOn) return;
      movesOn = on;
      if (on) window.addEventListener('touchmove', onTouchMove, { passive: false });
      else window.removeEventListener('touchmove', onTouchMove);
    };
    // The scrollbar: a press on the root's own scrollbar, then the page moving down, opens on the clock where it went.
    let onBar = false;
    let lastY = window.scrollY;
    const onPointerDown = (ev: PointerEvent) => {
      onBar = ev.target === document.documentElement && ev.clientX >= document.documentElement.clientWidth;
    };
    const onPointerUp = () => {
      onBar = false;
    };
    const onScroll = () => {
      const y = window.scrollY;
      if (onBar && y > lastY && armedNow()) {
        onBar = false;
        show('clock', false);
      }
      lastY = y;
    };
    // A page that changes under an armed world (pictures loaded, a feed's first page arriving) is read again once it
    // has settled, so the world still matches it when it is shown.
    let settleTimer = 0;
    const resized = new ResizeObserver(() => {
      // Not before the first read (the observer's first answer), nor while the world is shown and growing with the page.
      if (live || !props.current.armed || builtHeight < 0) return;
      const h = columnHeight();
      if (h === builtHeight) return;
      // Just back to flat: the windowed lists going back to their window is not a change of the page.
      if (performance.now() < rebaseUntil) {
        builtHeight = h;
        return;
      }
      window.clearTimeout(settleTimer);
      settleTimer = window.setTimeout(rebuild, 400);
    });
    const col0 = column();
    if (col0) resized.observe(col0);
    // The window turned (a phone or tablet rotated, or any window went from portrait to landscape or back): the world
    // was laid for the old width, so it goes at once, the flat page re-lays itself and is put at the same post
    // (`flatScrollTop` keeps the reader's place within it), and the world is built again for the new width. A reader who
    // was in the world goes back into it there, on the clock. A desktop window resized within its orientation keeps its
    // world, which fits the view to it (engine.ts `fit`). A world closing or following a link is left to finish.
    let width = window.innerWidth;
    let wide = window.innerWidth > window.innerHeight;
    let turnTimer = 0;
    let turnRow = -1;
    const onTurn = () => {
      if (Math.abs(window.innerWidth - width) < 1 || navigated || leavingRef.current) return;
      // Under a post the world is not laid again: once the post closes (`onChange`).
      if (panel.current()) {
        turnWaiting = true;
        return;
      }
      const across = window.innerWidth > window.innerHeight;
      const turned = across !== wide || matchMedia('(pointer: coarse)').matches;
      width = window.innerWidth;
      wide = across;
      if (!turned) return;
      const was = worldRef.current?.halt() ?? false;
      if (live && was !== false) {
        turnRow = was;
        row = was;
        placeFlat(true);
        hideLayer(true);
      }
      window.clearTimeout(turnTimer);
      turnTimer = window.setTimeout(() => {
        if (cancelled) return;
        if (turnRow >= 0) {
          row = turnRow;
          placeFlat(true);
          row = -1;
          openWanted = true;
          turnRow = -1;
        }
        if (props.current.armed || openWanted) rebuild(true);
      }, 250);
    };
    window.addEventListener('resize', onTurn);
    window.addEventListener('wheel', onWheel, { passive: false });
    window.addEventListener('keydown', onKey);
    window.addEventListener('touchstart', onTouchStart, { passive: true });
    window.addEventListener('touchend', onTouchEnd, { passive: true });
    window.addEventListener('touchcancel', onTouchEnd, { passive: true });
    window.addEventListener('pointerdown', onPointerDown, { passive: true });
    window.addEventListener('pointerup', onPointerUp, { passive: true });
    window.addEventListener('scroll', onScroll, { passive: true });

    void build().catch((error: unknown) => fail(error ?? new Error('world: build failed')));
    return () => {
      cancelled = true;
      unfollow();
      releasePop();
      unPanelNav();
      window.removeEventListener(WORLD_EVENT, onRequest);
      if (panel.current()) document.documentElement.removeAttribute(WORLD_POST_ATTR);
      panelRef.current = null;
      placeRef.current = () => false;
      openRef.current = () => {};
      abort.abort();
      window.clearTimeout(settleTimer);
      window.clearTimeout(turnTimer);
      window.removeEventListener('resize', onTurn);
      ctxCanvas?.removeEventListener('webglcontextlost', onCtxLost);
      ctxCanvas?.removeEventListener('webglcontextrestored', onCtxRestored);
      resized.disconnect();
      worldRef.current?.dispose();
      worldRef.current = null;
      window.removeEventListener('wheel', onWheel);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('touchstart', onTouchStart);
      movesOn = false;
      window.removeEventListener('touchmove', onTouchMove);
      window.removeEventListener('touchend', onTouchEnd);
      window.removeEventListener('touchcancel', onTouchEnd);
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('scroll', onScroll);
      document.removeEventListener('click', onNavStart, true);
      document.removeEventListener('click', onNavEnd);
      unNavigate();
      for (const el of behind) el.removeAttribute('inert');
      holdScroll(false);
      // Without scrolling: the page is already where the world left it. Not after a link in the sidebar, which has it.
      if (live && !navigated) before?.focus?.({ preventScroll: true });
    };
    // The world is built once per mount (and again only when the page changes under it while out of sight).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Each explicit request opens the world on the clock, as soon as it is built.
  useEffect(() => {
    if (asked > 0) openRef.current();
  }, [asked]);

  useEffect(() => {
    if (!leaving) return;
    const leave = () => {
      if (worldRef.current) {
        // The page behind goes to the camera's place before the opening plays backwards onto it.
        placeRef.current();
        worldRef.current.leave(() => props.current.onClosed());
      } else props.current.onClosed();
    };
    // A post open over the world closes first, its entries stepped back off.
    const panel = panelRef.current;
    if (panel?.current()) panel.close(leave);
    else leave();
  }, [leaving]);

  return createPortal(
    <div
      ref={rootRef}
      className="world"
      role="dialog"
      aria-label={t('world-label', { defaultValue: 'RMH in three dimensions' })}
      data-failed={failed || undefined}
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
        <p className="world__hint" data-hidden={moved || leaving || !shown || undefined}>
          <span>
            {touch
              ? t('world-swipe-hint', { defaultValue: 'Swipe to move along the page' })
              : t('world-scroll-hint', { defaultValue: 'Scroll to move along the page' })}
          </span>
          <ChevronDown aria-hidden />
        </p>
      )}

      <Button ref={backRef} variant="ghost" className="world__back" onClick={onLeave}>
        <Box aria-hidden />
        {t('world-back', { defaultValue: 'Back' })}
      </Button>

      {/* The tile a post was opened from, as a link: focus comes back to it when the post closes, and it opens the post
          over the world again. */}
      {tile && (
        <a
          ref={tileRef}
          href={tile.href}
          className="sr-only"
          onClick={(event) => {
            if (panelHref(event.currentTarget, event, window.location.origin) === null) return;
            event.preventDefault();
            openPostRef.current(tile.href, tile.label);
          }}
        >
          {t('post-by', { defaultValue: 'Post by {{name}}', name: tile.label })}
        </a>
      )}
      <WorldPost
        href={post}
        label={tile?.label ?? ''}
        start={start}
        onClose={() => panelRef.current?.close()}
        onLink={(href) => panelLinkRef.current(href)}
        onReturnFocus={() => tileRef.current?.focus({ preventScroll: true })}
        onRemove={(why, removed) => removeRef.current(why, removed)}
      />
    </div>,
    document.body,
  );
}
