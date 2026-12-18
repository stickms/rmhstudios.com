/**
 * The room, for every page of RMH Research: one scene (silo-scene.ts) kept for as long as the layout is mounted, and
 * the join between the router and that scene. Loaded lazily by RoomHost.tsx; three.js stays behind
 * `import('./silo-scene')`. It renders nothing.
 *
 * A navigation is a sheet's trip.
 *  - Room to page. The router is about to leave home: the scene is told to `hold` the sheet that was followed (the
 *    record's own, or a guest hung for the trip). The route's content mounts in `.rr-paper`, out of sight until the
 *    scene makes it the live sheet (`[data-silo-live]`, room.css); `sheetReady` goes out once the route has resolved
 *    and its style sheets are in, and the scene turns the paper over onto the page.
 *  - Page to room. `release`: the page's own element turns away, the scene's sheet carries it back to its place, and
 *    the room is left at that level, or at the level this history entry had.
 *  - Page to page. `hold` for the next page sends the one that is out back first. The page's element goes on showing
 *    the page that is leaving until it is edge-on: the next route's load is held that long (room-gate.ts, awaited in
 *    the layout route's `beforeLoad`), so the router keeps the old content, head and style sheets in place, and only
 *    then swaps. The new content mounts out of sight and comes on the next sheet.
 *  - A change of search parameters on one page (a filter, a page number) is the same sheet and moves nothing.
 *  - A deep link is sent by the server as a held sheet. The scene is made on idle, already holding it, and fades in
 *    behind with no trip. On a phone it is made at the first leave.
 *  - Still: the scene draws each state in place, and nothing waits.
 *
 * What it writes on the page: `data-room-phase` and `data-room` on `.rr` (with RoomHost's state), and on the sheet
 * `inert` until it is held, `data-silo-live` where the scene does not write it itself (a trip made by the scene's own
 * sheet), and `rr-paper--flying` (with `rr-paper--going` on the way out) for the tone of a sheet in flight.
 *
 * Back, or a second click, while a sheet is on its way is a navigation like any other: `tripFor` (room-routes.ts)
 * decides from the phase and the address the scene was last told to hold, so the scene is always told where the
 * sheet is to go, and `staleTarget` puts it right at once when the page that resolved is not the one it holds.
 *
 * It ends consistent. If a navigation never resolves, the scene is put back to what the page shows. If the page is
 * not the live sheet soon after its route resolved, the sheet is put down where it belongs at once; if that fails
 * too, the room is dropped and the pages are plain sheets.
 *
 * Cost: no frame loop of its own (the scene's is the only one). Two router subscriptions, one keydown and one click
 * listener, a ResizeObserver on the canvas, a MutationObserver on <html>'s attributes, and short timers around a
 * navigation. It sends no request of its own but the route preload on hover, which waits for the pointer to rest on a
 * sheet for 120 ms and is never sent when the reader asked for less data (Save-Data or the site's setting). A sheet that reaches `held` is written to
 * the lately row (paper/lately.ts, this browser only).
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useRouter, useRouterState, type ParsedLocation } from '@tanstack/react-router';
import { motionStill } from '@/lib/appearance/prefs';
import { orFallback } from '@/lib/errors/settle';
import { prefersLessData } from '@/lib/network-quality';
import { parseResearchSearch } from '@/lib/rmh-research/params';
import { SECTIONS, type PageKey } from '../page-keys';
import { paperLink } from '../paper-link';
import { pushLately } from '../paper/lately';
import { holdGate } from './room-gate';
import { dwell } from './silo-math';
import { inRoom, roomRouteFor, staleTarget, tripFor, type RoomRoute } from './room-routes';
import { FIRST_FRAME_MS, type RoomApi, type RoomBridge } from './RoomHost';
import { useSiloContent } from './silo-content';
import { PAGE_TO, type SiloEntry, type SiloTarget } from './silo-data';
import type {
  CreateSiloScene,
  SiloFacing,
  SiloHold,
  SiloLabel,
  SiloOptions,
  SiloPalette,
  SiloPhase,
  SiloRecord,
  SiloRect,
  SiloScene,
  SiloSearch,
} from './silo-types';

const LIVE = 'data-silo-live';
/** The longest the next page's load waits for the leaving sheet to turn away (it takes about 350 ms). */
const GATE_MS = 1210;
/** If the scene has not moved the sheet by then, there is nothing to wait for. */
const GATE_START_MS = 310;
/** After a route resolved, the page must be the live sheet within this, or it is put down at once. */
const WATCH_MS = 4130;
/** After that, how long the scene has to show the page before the room is dropped. */
const WATCH_LAST_MS = 730;
/** A navigation that has not resolved by then is taken as abandoned. */
const NAV_MS = 12030;
/** Style sheets of the new route get this long before the sheet turns over without them. */
const STYLE_MS = 800;
/** The pointer must rest on a sheet this long before its page is loaded ahead. */
const DWELL_MS = 120;

/** A phone gets the weaker picture: a coarse pointer on a small screen. */
function isPhone(): boolean {
  return window.matchMedia('(pointer: coarse)').matches && Math.min(window.innerWidth, window.innerHeight) < 600;
}

/**
 * The colours and faces of the sheets in the room, read from the canvas. They are light paper under dark ink in Day
 * and Night alike (owner, 2026-12-17): silo.css pins the `--silo-sheet-*` group on the canvas (the paper's Day values),
 * out of the themes' reach. The held page follows the theme. The kind and the meta line of a wall face are set in the
 * paper's typed hand (`--pp-mono`), the title and the note in its book face (`--pp-serif`).
 */
function readPalette(el: Element): SiloPalette {
  const cs = getComputedStyle(el);
  const v = (name: string) => cs.getPropertyValue(name).trim();
  return {
    paper: v('--silo-sheet-paper') || '#f5f4ee',
    ink: v('--silo-sheet-ink') || '#131311',
    muted: v('--silo-sheet-ink2') || '#4d4d47',
    rule: v('--silo-sheet-rule') || '#77776f',
    font: v('--pp-serif') || cs.fontFamily,
    mono: v('--pp-mono') || 'ui-monospace, Menlo, monospace',
  };
}

const readDir = (): 'ltr' | 'rtl' => (document.documentElement.dir === 'rtl' ? 'rtl' : 'ltr');

const rectOf = (el: Element): SiloRect => {
  const b = el.getBoundingClientRect();
  return { x: b.left, y: b.top, width: b.width, height: b.height };
};

/** Pages whose sheet the scene carries the whole way: the reader holds a pdf.js canvas and observers under it. */
const MESH_ONLY: ReadonlySet<string> = new Set<PageKey>(['reader']);

/** Keys the room does not take while the reader is in one of these. */
const BUSY = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="dialog"], [role="alertdialog"], dialog, [role="menu"], [role="listbox"]';

type How = 'go' | 'preload' | 'href';

export default function Room({ bridge }: { bridge: RoomBridge }) {
  const router = useRouter();
  const content = useSiloContent();
  const { canvas, probe } = bridge;

  const sceneRef = useRef<SiloScene | null>(null);
  /** True once the scene exists, so the effects that keep it in step can run. */
  const [up, setUp] = useState(false);
  /** What the scene last drew, one string per section, so a render that changed nothing sends nothing. */
  const sentRef = useRef<string[]>([]);
  const idsRef = useRef<string[]>([]);
  const searchRef = useRef<SiloSearch>({ active: false, text: '', label: content.sectionName.search });
  const st = useRef({
    phase: 'held' as SiloPhase,
    /** True while the page's own element is what the reader sees. */
    live: true,
    level: 0,
    /** The sheet that is out or on its way out; null in the room. */
    target: null as SiloHold | null,
    /** The address (pathname) the scene was last told to hold; null when it was last told to go to the room. */
    targetHref: null as string | null,
    /** The held sheet's face is a record's own, so its title is known without reading the page. */
    faceReal: false,
    /** Loads a sheet's page ahead once the pointer has rested on it (`DWELL_MS`). */
    dwell: dwell<SiloRecord>(DWELL_MS, (record) => {
      const hit = liveRef.current.find(record.id);
      if (hit) liveRef.current.follow(hit.entry.target, 'preload');
    }),
    paper: null as HTMLElement | null,
    meshOnly: false,
    /** The sheet is leaving the reader (the tone of the flight). */
    going: false,
    intent: null as SiloFacing | null,
    /** The words of the link last clicked, for a guest sheet's face. */
    clicked: { text: '', at: 0 },
    seq: 0,
    /** A navigation happened since load, so focus may move. */
    navigated: false,
    resolved: true,
    /** The address already written to Lately for this visit, so a sheet is kept once however it settles. */
    kept: null as string | null,
    gateDone: null as (() => void) | null,
    moved: false,
    watch: [] as number[],
    levels: new Map<string, number>(),
    restore: null as number | null,
    started: false,
    /** On a phone behind a page: the scene waits for the first leave. */
    deferred: false,
    dropped: false,
    /** The room's own ending, kept while React has this effect down and the canvas is still in the page. */
    limbo: null as { end: () => void; timer: number } | null,
  }).current;

  const root = (): HTMLElement | null => canvas.closest<HTMLElement>('.rr');
  const pageKey = (): string => root()?.getAttribute('data-rr-page') ?? 'other';
  const findPaper = (): HTMLElement | null => (pageKey() === 'home' ? null : (root()?.querySelector<HTMLElement>(':scope > main > .rr-paper') ?? null));

  // ── where a sheet leads ──
  /** Follow a target: go there, load it ahead, or say its address. One switch, so the three never disagree. */
  const follow = (target: SiloTarget, how: How): string | null => {
    const run = (href: string, go: () => unknown, preload: () => Promise<unknown>): string => {
      if (how === 'go') void go();
      else if (how === 'preload') void orFallback(preload(), undefined, { source: 'rmh-research:room-preload' });
      return href;
    };
    switch (target.kind) {
      case 'paper': {
        const link = paperLink(target.workId);
        if (!link) return null;
        if (link.kind === 'external') {
          if (how === 'go') window.location.assign(link.href);
          return null;
        }
        if (link.to === '/rmh-research/paper/doi/$') {
          const o = { to: link.to, params: link.params } as const;
          return run(router.buildLocation(o).href, () => router.navigate(o), () => router.preloadRoute(o));
        }
        const o = { to: link.to, params: link.params } as const;
        return run(router.buildLocation(o).href, () => router.navigate(o), () => router.preloadRoute(o));
      }
      case 'reader': {
        const o = { to: '/rmh-research/read/$paperId', params: { paperId: target.workId } } as const;
        return run(router.buildLocation(o).href, () => router.navigate(o), () => router.preloadRoute(o));
      }
      case 'researcher': {
        const o = { to: '/rmh-research/authors/$authorId', params: { authorId: target.id } } as const;
        return run(router.buildLocation(o).href, () => router.navigate(o), () => router.preloadRoute(o));
      }
      case 'field': {
        const o = { to: '/rmh-research/fields/$fieldId', params: { fieldId: target.slug } } as const;
        return run(router.buildLocation(o).href, () => router.navigate(o), () => router.preloadRoute(o));
      }
      case 'search': {
        const o = { to: '/rmh-research/search', search: { q: target.q } } as const;
        // A search spends the indexes' allowances: it is never loaded ahead (the route's loader skips a preload too).
        return run(router.buildLocation(o).href, () => router.navigate(o), () => Promise.resolve());
      }
      case 'page': {
        const o = { to: PAGE_TO[target.page] } as const;
        return run(router.buildLocation(o).href, () => router.navigate(o), () => router.preloadRoute(o));
      }
      case 'href': {
        const o = { href: target.href } as const;
        // `href` is a navigation option; the router's location builder reads it too, but its type does not say so
        return run(router.buildLocation(o as never).href, () => router.navigate(o as never), () => router.preloadRoute(o as never));
      }
      case 'external':
        if (how === 'go') window.location.assign(target.href);
        return null;
    }
  };

  const find = (id: string): { entry: SiloEntry; section: number } | null => {
    for (const [section, list] of content.entries.entries()) {
      const entry = list.find((e) => e.record.id === id);
      if (entry) return { entry, section };
    }
    const entry = content.below.find((e) => e.record.id === id);
    return entry ? { entry, section: -1 } : null;
  };

  /** The sheet on the wall that leads to an address: the one the reader followed, else the first in the row's section. */
  const sheetAt = (address: string, row: RoomRoute): { entry: SiloEntry; section: number; facing: SiloFacing } | null => {
    const facingOf = (e: SiloEntry, section: number): SiloFacing => (section < 0 ? { kind: 'below', id: e.record.id } : { kind: 'record', id: e.record.id });
    const intent = st.intent;
    if (intent && (intent.kind === 'record' || intent.kind === 'below')) {
      const hit = find(intent.id);
      if (hit && follow(hit.entry.target, 'href') === address) return { ...hit, facing: intent };
    }
    const order = content.entries.map((list, section) => ({ list, section }));
    // the row's own section first, then the others, then the row under the ring
    order.sort((a, b) => Number(b.section === row.sectionIndex) - Number(a.section === row.sectionIndex));
    order.push({ list: content.below, section: -1 });
    for (const { list, section } of order) {
      const entry = list.find((e) => follow(e.target, 'href') === address);
      if (entry) return { entry, section, facing: facingOf(entry, section) };
    }
    return null;
  };

  const titleFor = (key: PageKey): string => {
    const w = content.words;
    const names: Partial<Record<PageKey, string>> = {
      search: w.pageName.search,
      paper: w.paper,
      fields: w.pageName.fields,
      field: w.field,
      topic: w.pageName.topics,
      authors: w.pageName.register,
      author: w.researcher,
      rindex: w.pageName['rindex-method'],
      reader: w.pageName.reader,
      library: w.pageName.library,
      sources: w.pageName.sources,
      psychology: w.pageName.psychology,
      leak: w.pageName['feature-leak'],
      optimization: w.pageName.optimization,
    };
    return names[key] ?? content.siteName;
  };
  const kindFor = (key: PageKey): string => {
    const w = content.words;
    return key === 'paper' || key === 'reader' ? w.paper : key === 'author' ? w.researcher : key === 'field' ? w.field : key === 'leak' || key === 'optimization' ? w.report : w.page;
  };

  /** The route id of an address, or undefined when no route of the microsite draws it. */
  const idOf = (loc: ParsedLocation): string | undefined => {
    const [, raw, found] = router.getMatchedRoutes(loc.pathname);
    return found && !(found.path !== '/' && raw['**']) ? found.id : undefined;
  };
  const keyOf = (loc: ParsedLocation): string => loc.state.__TSR_key ?? loc.href;

  /** What the scene is asked to hold for an address. `title`: the page's own name when it is already drawn. */
  const targetFor = (row: RoomRoute, loc: ParsedLocation, title?: string): SiloHold => {
    const hit = sheetAt(loc.pathname + loc.searchStr, row);
    const intent = st.intent;
    st.intent = null;
    // The paper's back is the paper the page is on: the theme's own, from the tokens on the probe.
    const cs = getComputedStyle(probe);
    const back = { paper: cs.getPropertyValue('--pp-paper').trim() || cs.backgroundColor, rule: cs.getPropertyValue('--pp-rule').trim() || cs.borderTopColor };
    st.faceReal = !!hit;
    const rect = st.paper ? rectOf(st.paper) : rectOf(probe);
    if (hit) {
      const r = hit.entry.record;
      return {
        from: hit.facing,
        sectionIndex: hit.section < 0 ? null : hit.section,
        level: hit.section < 0 ? 0 : hit.section + 1,
        face: { kind: r.kind, title: r.title, meta: r.meta },
        back,
        rect,
      };
    }
    const said = performance.now() - st.clicked.at < 1500 ? st.clicked.text : '';
    const face = { kind: kindFor(row.key), title: title || said || titleFor(row.key), meta: '' };
    // an unknown address hangs where the room is
    if (row.level === null) return { from: null, sectionIndex: st.level > 0 ? st.level - 1 : null, level: st.level, face, back, rect };
    // a typed question leaves from the blank sheet
    const ring = row.from === 'ring' && row.sectionIndex !== null && (!intent || intent.kind === 'section');
    return { from: ring ? { kind: 'section', index: row.sectionIndex ?? 0 } : null, sectionIndex: row.sectionIndex, level: row.level, face, back, rect };
  };

  // ── the sheet element ──
  /** Write on the sheet what its phase means for the page. */
  const mark = (paper: HTMLElement, phase: SiloPhase, live: boolean): void => {
    const held = phase === 'held';
    paper.inert = !held;
    if (held) paper.setAttribute(LIVE, '');
    else if (!live) paper.removeAttribute(LIVE);
    const flying = live && !held;
    paper.classList.toggle('rr-paper--flying', flying);
    paper.classList.toggle('rr-paper--going', flying && st.going);
  };
  const unmark = (paper: HTMLElement): void => {
    paper.inert = false;
    paper.classList.remove('rr-paper--flying', 'rr-paper--going');
  };
  /** Give the scene the sheet that is in the document now. Runs before paint whenever the route's content changed. */
  const attach = (): void => {
    const scene = sceneRef.current;
    if (!scene) return;
    const paper = findPaper();
    const mesh = !!paper && MESH_ONLY.has(pageKey());
    if (paper === st.paper && mesh === st.meshOnly) return;
    if (st.paper && st.paper !== paper) unmark(st.paper);
    st.paper = paper;
    st.meshOnly = mesh;
    scene.setSheetElement(paper && !mesh ? paper : null);
    if (!paper) return;
    mark(paper, st.phase, st.phase === 'held');
    // a sheet that landed before its page was in the document landed on a guess: it is refitted to the page
    if (st.phase === 'held') scene.setHoldRect(rectOf(paper));
  };

  // ── ending consistent ──
  const clearWatch = (): void => {
    for (const id of st.watch.splice(0)) window.clearTimeout(id);
  };
  const later = (fn: () => void, ms: number): void => {
    st.watch.push(window.setTimeout(fn, ms));
  };
  /**
   * A watchdog's verdict waits for a tab that can be seen. The scene steps a trip only in frames, and a hidden tab
   * gets none, so a trip that ended while the reader was elsewhere is late and not lost: judged then, it would drop
   * the room for the rest of the visit.
   */
  const whenSeen = (fn: () => void, ms: number): void => {
    if (!document.hidden) return fn();
    document.addEventListener('visibilitychange', () => later(() => whenSeen(fn, ms), ms), { once: true });
  };
  const openGate = (): void => {
    st.gateDone?.();
    // nothing shows the leaving page, or nothing travels: the next page may come at once
    if (motionStill() || !st.paper || !st.live) return;
    let done: () => void = () => {};
    const until = new Promise<void>((resolve) => {
      done = resolve;
    });
    st.gateDone = () => {
      st.gateDone = null;
      done();
    };
    st.moved = false;
    holdGate(until);
    const mine = st.gateDone;
    window.setTimeout(() => {
      if (st.gateDone === mine) mine();
    }, GATE_MS);
    window.setTimeout(() => {
      if (st.gateDone === mine && !st.moved) mine();
    }, GATE_START_MS);
  };

  const dropRef = useRef<() => void>(() => {});
  /**
   * Make the scene agree with the page: a sheet held under a page, no sheet out on home. `stale`: the scene was holding
   * something else (a Back that came while a trip was under way, a redirect that landed elsewhere), so what it holds is
   * forgotten and the page that is shown is held now, with no trip.
   */
  const reconcile = (stale = false): void => {
    const scene = sceneRef.current;
    if (!scene) return;
    attach();
    const paper = st.paper;
    if (!paper) {
      if (st.target || st.targetHref !== null || st.phase !== 'room') {
        st.target = null;
        st.targetHref = null;
        scene.release({ instant: true });
      }
      return;
    }
    if (!stale && st.phase === 'held' && paper.hasAttribute(LIVE)) return;
    const loc = router.state.location;
    if (stale) st.target = null;
    const target = st.target ?? targetFor(roomRouteFor(pageKey() === 'status' ? undefined : idOf(loc)), loc);
    st.target = target;
    st.targetHref = loc.pathname;
    scene.hold({ ...target, rect: rectOf(paper) }, { instant: true });
    scene.sheetReady();
    // the scene could not show it either: the pages are plain sheets from here on
    later(
      () =>
        whenSeen(() => {
          if (st.paper && !(st.phase === 'held' && st.paper.hasAttribute(LIVE))) dropRef.current();
        }, WATCH_LAST_MS),
      WATCH_LAST_MS,
    );
  };

  /** Focus goes to the page once it is held and its route is in, after a navigation and never on first load. */
  const settle = (): void => {
    if (st.phase !== 'held' || !st.resolved || !st.navigated || !st.paper) return;
    st.navigated = false;
    clearWatch();
    document.getElementById('main')?.focus({ preventScroll: true });
  };

  const goHome = (): void => void router.navigate({ to: '/rmh-research' });

  /**
   * A sheet that reached `held` is one the reader held lately. Never a result list or a status page (a question is
   * asked again, and the status page is no sheet of the room). The title is the record's own when the sheet came from
   * a wall face, else the page's `h1`, because the words of a link are not a name.
   */
  const keep = (): void => {
    const paper = st.paper;
    const target = st.target;
    const key = pageKey();
    const path = router.state.location.pathname;
    if (st.phase !== 'held' || !st.resolved || st.kept === path) return;
    if (!paper || !target || st.dropped || key === 'search' || key === 'status' || key === 'home' || key === 'other') return;
    const h1 = paper.querySelector('h1')?.textContent?.trim().replace(/\s+/g, ' ') ?? '';
    const title = st.faceReal ? target.face.title : h1;
    if (!title) return;
    st.kept = path;
    pushLately({ href: path, kind: target.face.kind, title, meta: target.face.meta });
  };

  // The scene and the listeners are set up once and call whatever these are now.
  const live = { content, find, follow, targetFor, attach, reconcile, settle, keep, openGate, goHome, idOf, keyOf };
  const liveRef = useRef(live);
  liveRef.current = live;

  const api = useMemo<RoomApi>(
    () => ({
      face: (to) => sceneRef.current?.face(to),
      turnBy: (columns) => sceneRef.current?.turnBy(columns),
      setLevel: (level) => {
        st.level = level;
        bridge.setLevel(level);
        sceneRef.current?.setLevel(level);
      },
      setSearch: (search) => {
        searchRef.current = search;
        sceneRef.current?.setSearch(search);
      },
      intend: (to) => {
        st.intent = to;
      },
    }),
    [bridge, st],
  );

  // ── the room ──
  useEffect(() => {
    // React takes this effect down and puts it up again around a tree it hides for a moment (a boundary above waiting
    // on a chunk, the not-found page), with the canvas still in the page. The room is not ended by that: a context
    // let go of cannot be had again on the same canvas. It ends when the canvas has left the page.
    const until = (end: () => void) => () => {
      if (!canvas.isConnected) return end();
      const timer = window.setInterval(() => {
        if (canvas.isConnected) return;
        window.clearInterval(timer);
        st.limbo = null;
        end();
      }, 1000);
      st.limbo = { end, timer };
    };
    if (st.limbo) {
      const { end, timer } = st.limbo;
      window.clearInterval(timer);
      st.limbo = null;
      return until(end);
    }
    let cancelled = false;
    let scene: SiloScene | null = null;
    let ro: ResizeObserver | null = null;
    let mo: MutationObserver | null = null;
    let firstFrame = 0;
    const seen = () => scene?.setVisible(!document.hidden);
    const unwatch = () => {
      ro?.disconnect();
      mo?.disconnect();
      ro = mo = null;
      document.removeEventListener('visibilitychange', seen);
    };
    const stop = () => {
      unwatch();
      clearWatch();
      window.clearTimeout(firstFrame);
      st.dwell.cancel();
      st.gateDone?.();
      scene?.dispose();
      scene = null;
      sceneRef.current = null;
      sentRef.current = [];
      idsRef.current = [];
      if (st.paper) unmark(st.paper);
      st.paper = null;
      st.target = null;
      st.phase = 'held';
      st.live = true;
    };
    /** The room is over for this visit: every page is a plain sheet, and home is the document. */
    const drop = () => {
      stop();
      st.dropped = true;
      if (cancelled) return;
      const el = root();
      el?.setAttribute('data-room', 'flat');
      el?.setAttribute('data-room-phase', pageKey() === 'home' ? 'room' : 'held');
      bridge.setMode('flat');
      bridge.setPhase('held');
      bridge.setApi(null);
      setUp(false);
    };
    dropRef.current = drop;

    const onPhase = (phase: SiloPhase, isLive: boolean): void => {
      st.phase = phase;
      st.live = isLive;
      st.moved = true;
      if (!isLive) st.going = false;
      if (st.paper) mark(st.paper, phase, isLive);
      // The attribute is written here, in the scene's own frame, so the fixed layers under the sheet are gone before
      // its transform is drawn; React's state follows.
      root()?.setAttribute('data-room-phase', phase);
      bridge.setPhase(phase);
      if (!isLive || phase === 'held' || phase === 'room') st.gateDone?.();
      if (phase === 'held') {
        liveRef.current.settle();
        liveRef.current.keep();
      }
      if (phase === 'room' && st.restore !== null) {
        const to = st.restore;
        st.restore = null;
        st.level = to;
        bridge.setLevel(to);
        scene?.setLevel(to);
      }
    };

    const start = async () => {
      if (st.started || st.dropped) return;
      st.started = true;
      st.deferred = false;
      try {
        const mod: { createSiloScene: CreateSiloScene } = await import('./silo-scene');
        if (cancelled) return;
        const now = liveRef.current;
        // The room starts from the page as it is now: behind a sheet it starts holding it, with no trip.
        st.paper = findPaper();
        st.meshOnly = !!st.paper && MESH_ONLY.has(pageKey());
        const loc = router.state.location;
        const hold = st.paper
          ? now.targetFor(roomRouteFor(pageKey() === 'status' ? undefined : now.idOf(loc)), loc, st.paper.querySelector('h1')?.textContent?.trim().slice(0, 140))
          : null;
        let still = motionStill();
        const options: SiloOptions = {
          name: now.content.siteName,
          sections: now.content.sections,
          below: now.content.below.map((e) => e.record),
          palette: readPalette(canvas),
          search: searchRef.current,
          still,
          dir: readDir(),
          lite: isPhone(),
          hold,
          decals: now.content.decals.map(({ id, text }) => ({ id, text })),
          onGo: (record: SiloRecord) => {
            const hit = liveRef.current.find(record.id);
            if (!hit) return;
            st.intent = hit.section < 0 ? { kind: 'below', id: record.id } : { kind: 'record', id: record.id };
            liveRef.current.follow(hit.entry.target, 'go');
          },
          onPhase,
          // The pointer has to rest on a sheet for DWELL_MS before its page is loaded ahead; passing over ten sheets in a
          // second sends nothing, and a reader who asked to save data is never preloaded for.
          onHover: (record) => st.dwell.to(record && !prefersLessData() ? record : null),
          onDecal: (id) => {
            const decal = liveRef.current.content.decals.find((d) => d.id === id);
            if (decal) window.location.assign(decal.href);
          },
          onLevel: (n) => {
            st.level = n;
            bridge.setLevel(n);
            liveRef.current.content.wake();
          },
          onSearchRequest: () => bridge.home.current?.openSearch(),
          onDismiss: () => {
            // beside a sheet on its way or held the wall means the room; in the room it lets go of the blank sheet,
            // and so does the scene itself as a trip from the room begins (the question typed there is on its way)
            if (st.target && st.phase !== 'room') return liveRef.current.goHome();
            bridge.home.current?.cancelSearch();
            // The scene asks from inside a click, a wheel tick or a drag and goes on with it once the blank sheet
            // is let go. React's state lands later, so the scene is told now.
            scene?.setSearch({ ...searchRef.current, active: false });
          },
          onFirstFrame: () => {
            if (cancelled) return;
            // A room that comes after the document was given to the reader takes over only if they have not begun on it.
            const page = root()?.querySelector('.silo-page');
            if (bridge.mode() === 'flat' && page && (window.scrollY > 0 || page.contains(document.activeElement))) return drop();
            window.clearTimeout(firstFrame);
            root()?.setAttribute('data-room', 'scene');
            bridge.setMode('scene');
          },
          onLost: drop,
        };
        scene = mod.createSiloScene(canvas, options);
        sceneRef.current = scene;
        st.target = hold;
        st.phase = hold ? 'held' : 'room';
        st.live = !!hold;
        bridge.setPhase(st.phase);
        if (st.paper) {
          scene.setSheetElement(st.meshOnly ? null : st.paper);
          mark(st.paper, 'held', true);
        }
        sentRef.current = now.content.sections.map((s) => JSON.stringify(s.records));
        idsRef.current = now.content.sections.map((s) => s.records.map((r) => r.id).join('\n'));
        ro = new ResizeObserver(() => {
          // taken out of the layout behind a held page on iOS (room.css): there is nothing to fit
          if (!canvas.clientWidth) return;
          scene?.resize();
          if (st.phase === 'held' && st.paper) scene?.setHoldRect(rectOf(st.paper));
        });
        ro.observe(canvas);
        document.addEventListener('visibilitychange', seen);
        // The Still setting and the reading direction arrive as attribute changes on <html>, among many that are
        // neither. Two cheap reads tell them apart. The theme is not watched: the room's sheets are the same in all.
        let dir = readDir();
        mo = new MutationObserver(() => {
          const nextStill = motionStill();
          const nextDir = readDir();
          if (nextStill !== still) {
            still = nextStill;
            scene?.setStill(still);
          }
          if (nextDir !== dir) {
            dir = nextDir;
            scene?.setDir(dir);
          }
        });
        mo.observe(document.documentElement, { attributes: true });
        seen();
        bridge.setApi(api);
        setUp(true);
        // A scene that was made and never drew (a hidden tab aside) is not coming: the pages stay plain sheets.
        firstFrame = window.setTimeout(() => {
          if (!cancelled && !document.hidden && bridge.mode() !== 'scene') drop();
        }, FIRST_FRAME_MS);
      } catch {
        // No context after all, or the chunk did not load: the pages stay plain sheets.
        drop();
      }
    };

    // ── the router ──
    const before = (e: { fromLocation?: ParsedLocation; toLocation: ParsedLocation }): void => {
      const from = e.fromLocation;
      const to = e.toLocation;
      if (!from || !inRoom(to.pathname)) return;
      const now = liveRef.current;
      const row = roomRouteFor(now.idOf(to));
      const trip = tripFor(roomRouteFor(now.idOf(from)).key, row, st.phase, st.targetHref, { from: from.pathname, to: to.pathname });
      // a filter, a page number, an anchor: the same sheet
      if (trip.act === 'none' && to.pathname === from.pathname) return;
      if (trip.storeLevel) st.levels.set(now.keyOf(from), st.level);
      st.navigated = true;
      st.resolved = false;
      st.kept = null;
      if (!scene) {
        if (st.deferred) void start();
        return;
      }
      if (row.redirect) return;
      const seq = (st.seq += 1);
      clearWatch();
      // abandoned: the address changed back, or the load never ended
      later(() => {
        if (seq === st.seq && !st.resolved) liveRef.current.reconcile();
      }, NAV_MS);
      // the scene carries this page itself, so it is told where the page is now (it may have been scrolled)
      if (st.paper && st.meshOnly && st.phase === 'held') scene.setHoldRect(rectOf(st.paper));
      st.going = !!st.paper && st.live;
      if (row.key === 'home') {
        // the address names a level (`#fields`), or this history entry had one
        const named = SECTIONS.findIndex((id) => id === to.hash);
        st.restore = named >= 0 ? named + 1 : (st.levels.get(now.keyOf(to)) ?? null);
        if (trip.act === 'level') {
          // already in the room: only the level is this history entry's
          if (st.restore !== null) api.setLevel(st.restore);
          st.restore = null;
          return;
        }
        if (trip.act === 'release') {
          st.target = null;
          st.targetHref = null;
          now.openGate();
          scene.release();
        }
        return;
      }
      if (trip.act === 'hold') {
        st.target = now.targetFor(row, to);
        st.targetHref = to.pathname;
        now.openGate();
        scene.hold(st.target);
      }
    };

    const resolved = (e: { toLocation: ParsedLocation }): void => {
      if (!inRoom(e.toLocation.pathname)) return;
      st.resolved = true;
      const now = liveRef.current;
      // what the wall repeats: the question, the field or the researcher of the page that is open
      const match = router.state.matches.at(-1);
      const row = roomRouteFor(match?.routeId);
      if (row.wall !== 'same' && match) {
        const params: Record<string, unknown> = { ...match.params };
        const search = parseResearchSearch({ ...match.search });
        bridge.setEcho((was) => {
          if (row.wall === 'results') {
            const q = search.q?.trim();
            return q && JSON.stringify(was.search) !== JSON.stringify({ ...search, q }) ? { ...was, search: { ...search, q } } : was;
          }
          const id = row.wall === 'papers' ? params.fieldId : params.authorId;
          if (typeof id !== 'string') return was;
          if (row.wall === 'papers') return was.field === id ? was : { ...was, field: id };
          return was.author === id ? was : { ...was, author: id };
        });
      }
      if (!scene) return;
      now.attach();
      const seq = st.seq;
      // The scene holds something other than the page that resolved (a Back that came while a trip was under way, a
      // redirect that landed elsewhere): it is put right at once, before the sheet is shown.
      if (staleTarget(st.targetHref, e.toLocation.pathname, row.key)) return now.reconcile(true);
      if (!st.paper) {
        // home: whatever was out is on its way back, or is put back now
        if (st.target) now.reconcile();
        return;
      }
      // a page reached without a trip being asked for (a redirect, a route that failed into its error page)
      if (!st.target) return now.reconcile();
      const t0 = performance.now();
      const ready = (): void => {
        if (seq !== st.seq || !scene) return;
        const waiting = performance.now() - t0 < STYLE_MS && Array.from(document.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]')).some((l) => !l.sheet);
        if (waiting) return later(ready, 40);
        scene.sheetReady();
        now.settle();
        now.keep();
        later(
          () =>
            whenSeen(() => {
              if (seq === st.seq) liveRef.current.reconcile();
            }, WATCH_MS),
          WATCH_MS,
        );
      };
      later(ready, 0);
    };

    const offBefore = router.subscribe('onBeforeNavigate', before);
    const offResolved = router.subscribe('onResolved', resolved);

    // ── the page's own ways back to the room ──
    const onKey = (e: KeyboardEvent): void => {
      if (e.key !== 'Escape' || e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return;
      // long work is not left by a stray key: never from the reader, a field, a dialog or a menu
      // the reader with a PDF open is long work; its picker (no file yet) leaves like any other sheet
      if (!scene || st.phase !== 'held' || !st.paper || (pageKey() === 'reader' && !st.paper.querySelector('.rd-drop'))) return;
      const target = e.target instanceof Element ? e.target : null;
      // an open disclosure (Cite) takes the key to close itself
      if (target?.closest('[aria-expanded="true"]')) return;
      if (target?.closest(BUSY) || document.querySelector('[role="dialog"], [role="alertdialog"], dialog[open], [aria-modal="true"]')) return;
      e.preventDefault();
      liveRef.current.goHome();
    };
    const onClick = (e: MouseEvent): void => {
      const a = e.target instanceof Element ? e.target.closest('a') : null;
      if (a && root()?.contains(a)) st.clicked = { text: (a.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 140), at: performance.now() };
    };
    // A press in the room takes focus off a mirrored sheet that a key had brought into sight, but not off the field.
    const onDown = (): void => {
      const at = document.activeElement;
      if (at instanceof HTMLElement && !at.closest('[data-ask]') && at.closest('.silo-page')) at.blur();
    };
    window.addEventListener('keydown', onKey);
    document.addEventListener('click', onClick, true);
    canvas.addEventListener('pointerdown', onDown);

    // On a phone behind a page the scene waits for the first leave: the page is what was asked for.
    st.deferred = isPhone() && pageKey() !== 'home';
    if (!st.deferred) void start();

    return until(() => {
      cancelled = true;
      offBefore();
      offResolved();
      window.removeEventListener('keydown', onKey);
      document.removeEventListener('click', onClick, true);
      canvas.removeEventListener('pointerdown', onDown);
      stop();
      st.started = false;
      bridge.setApi(null);
    });
    // Set up once: everything it reads later comes through liveRef.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // ── the sheet in the document, before paint, whenever the route's content changed ──
  const shown = useRouterState({ select: (s) => s.matches.map((m) => `${m.id}:${m.status}`).join('|') });
  useLayoutEffect(() => {
    attach();
    // `attach` reads the document; `shown` and `up` say when it changed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shown, up]);

  // ── keep the room in step with the data and the words ──
  const { sections, below, siteName, decals } = content;
  const recordsKey = sections.map((s) => JSON.stringify(s.records)).join('\n');
  const belowKey = JSON.stringify(below.map((e) => e.record));
  const labelKey = JSON.stringify(sections.map((s): SiloLabel => ({ name: s.name, line: s.line })));
  const decalKey = JSON.stringify(decals.map(({ id, text }) => ({ id, text })));
  useEffect(() => {
    const scene = sceneRef.current;
    if (!scene || !up) return;
    liveRef.current.content.sections.forEach((s, i) => {
      const key = JSON.stringify(s.records);
      if (sentRef.current[i] === key) return;
      const ids = s.records.map((r) => r.id).join('\n');
      // Sheets fall again when the section at the eye gets other records. A list that arrives for a section out of
      // sight, or a word that changed on the same records, is drawn in place.
      const fall = st.level === i + 1 && idsRef.current[i] !== ids;
      sentRef.current[i] = key;
      idsRef.current[i] = ids;
      scene.setRecords(i, s.records, fall);
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [up, recordsKey]);
  useEffect(() => {
    if (up) sceneRef.current?.setBelow(liveRef.current.content.below.map((e) => e.record));
  }, [up, belowKey]);
  useEffect(() => {
    if (up) sceneRef.current?.setLabels(JSON.parse(labelKey) as SiloLabel[]);
  }, [up, labelKey]);
  useEffect(() => {
    if (up) sceneRef.current?.setName(siteName);
  }, [up, siteName]);
  useEffect(() => {
    if (up) sceneRef.current?.setDecals(JSON.parse(decalKey) as { id: 'light' | 'motion' | 'account' | 'studio'; text: string }[]);
  }, [up, decalKey]);

  return null;
}

