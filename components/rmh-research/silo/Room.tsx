/**
 * The room, for every page of RMH Research: one scene (silo-scene.ts) kept for as long as the layout is mounted, and
 * the join between the router and that scene. Loaded lazily by RoomHost.tsx; three.js stays behind
 * `import('./silo-scene')`. It renders nothing.
 *
 * Every list is a place on the wall (place.ts). A navigation is one of four things, decided by `tripBetween`
 * (room-routes.ts) from the two addresses, the phase and what the scene was last told:
 *  - Place to place (`travel`). The present sheets sink and the new place's fall from above, or the other way round
 *    (`tripDir` of the two ranks). The camera never moves. The destination hangs at once as six blank sheets when its
 *    data has not come (or as the place the room already knows), and `fillPlace` prints the sheets where they hang when
 *    the page publishes them (`usePublishPlace`, RoomHost.tsx): no second fall. A leaf held over the place being left
 *    goes back to the wall in the same motion.
 *  - Place to leaf (`hold`). The sheet that was followed (a record of the place, a sheet of the way back, the title
 *    sheet, or a guest hung for the trip) is taken to the reader. The route's content mounts in `.rr-paper`, out of
 *    sight until the scene makes it the live sheet (`[data-silo-live]`, room.css); `sheetReady` goes out once the
 *    route has resolved and its style sheets are in, and the scene turns the paper over onto the page. Leaf to leaf
 *    sends the one that is out back first. The next route's load is held while the leaving page turns edge-on
 *    (room-gate.ts).
 *  - Leaf to its place (`release`). The page's element turns away and the scene's sheet carries it back, to the row
 *    it came from.
 *  - A change of search parameters that leaves the list alone is the same place and moves nothing.
 * A place route that does not publish yet (`PLACES_LIVE`, room-routes.ts) is a leaf to the room: a held sheet.
 * A deep link is sent by the server as the place or the held leaf; the scene starts settled in it, with no trip. On a
 * phone behind a page it is made at the first leave.
 * Still: the scene draws each state in place, and nothing waits.
 *
 * Keys. Escape in a place goes to `place.back[0]`; on a leaf, to the last place. Scrolling never travels: Next and
 * Previous are sheets on the wall, followed by a push. The row at the eye is kept for each history entry, so Back
 * returns to it.
 *
 * What it writes on the page: `data-room-phase` and `data-room` on `.rr` (with RoomHost's state), and on the sheet
 * `inert` until it is held, `data-silo-live` where the scene does not write it itself (a trip made by the scene's own
 * sheet), and `rr-paper--flying` (with `rr-paper--going` on the way out) for the tone of a sheet in flight.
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
import { useTranslation } from 'react-i18next';
import { useThemeStore } from '@/stores/themeStore';
import { motionStill } from '@/lib/appearance/prefs';
import { orFallback } from '@/lib/errors/settle';
import { readJson, writeJson } from '@/lib/core/persist';
import { prefersLessData } from '@/lib/network-quality';
import { type PageKey } from '../page-keys';
import { paperLink } from '../paper-link';
import { pushLately } from '../paper/lately';
import { holdGate } from './room-gate';
import { classifyAddress, rankOf, tripDir } from './place';
import { dwell, PLACE_ROWS, PLACE_ROWS_LITE, placeCapacity, rowOfIndex } from './silo-math';
import { inRoom, PLACES_LIVE, roomRouteFor, sideOf, staleTarget, tripBetween, type RoomRoute, type TripSide } from './room-routes';
import { FIRST_FRAME_MS, type Published, type RoomApi, type RoomBridge } from './RoomHost';
import { useSiloContent } from './silo-content';
import { backEntries, type SiloTarget } from './silo-data';
import { navOf, neverPreload } from './follow';
import type {
  CreateSiloScene,
  Place,
  PlaceSheet,
  SiloFacing,
  SiloHold,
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
const BUSY = 'input:not([type="checkbox"], [type="radio"], [type="button"], [type="submit"], [type="reset"], [type="range"], [type="file"]), textarea, select, [contenteditable]:not([contenteditable="false"]), [role="dialog"], [role="alertdialog"], dialog, [role="menu"], [role="listbox"]';


const ROOT = '/rmh-research';
/** The sheets a place hangs while its data is on its way. */
const BLANKS = 6;
const blankSheets = (): PlaceSheet[] =>
  Array.from({ length: BLANKS }, (_, i) => ({ record: { id: `blank:${i}`, kind: '', title: '', meta: '', open: 'go' as const, blank: true as const }, target: { kind: 'retry' as const }, role: 'leaf' as const }));
/**
 * The place as the scene is given it: a place with no sheets yet hangs blanks; Previous and Next are sheets of the place
 * like any other, Previous after the choices (the start of the list) and Next after the last record (the end), and
 * each travels by a push (owner's critique, 2026-12-19). A list that would overflow the wall loses its last records,
 * never the pager.
 */
export const withPager = (place: Place, words: { prev: string; next: string }, capacity: number): Place => {
  if (place.state === 'loading' && place.sheets.length === 0) return { ...place, sheets: blankSheets() };
  const prev = place.prev;
  const next = place.next;
  // (the lobby's `next` is the first of its own five places)
  if (place.state !== 'ready' || place.id === ROOT || (!prev && !next)) return place;
  // The pages of one list (Results 21 to 40) are its start and its end: Previous after the choices, Next after the last
  // record. A neighbour in the ring of places (Fields to Researchers) is another place, and hangs last, so the first
  // sheets nearest the title are the list's own.
  const path = (href: string): string => href.split(/[?#]/)[0] ?? '';
  const paged = (l: { href: string } | undefined): boolean => !!l && path(l.href) === path(place.id);
  const pager = (id: 'prev' | 'next', kind: string, link: { href: string; title: string }): PlaceSheet => ({
    record: { id: `pager:${id}`, kind, title: link.title, meta: '', open: 'go' },
    target: { kind: 'href', href: link.href },
    role: 'place',
  });
  const room = capacity - (prev ? 1 : 0) - (next ? 1 : 0);
  const choices = place.sheets.filter((s) => s.role === 'choice');
  const records = place.sheets.filter((s) => s.role !== 'choice').slice(0, Math.max(0, room - choices.length));
  return {
    ...place,
    sheets: [
      ...choices,
      ...(prev && paged(prev) ? [pager('prev', words.prev, prev)] : []),
      ...records,
      ...(next && paged(next) ? [pager('next', words.next, next)] : []),
      ...(prev && !paged(prev) ? [pager('prev', words.prev, prev)] : []),
      ...(next && !paged(next) ? [pager('next', words.next, next)] : []),
    ],
  };
};
const headOf = (p: Place) => ({ title: p.title, line: p.line, back: p.back, prev: p.prev, next: p.next });

type How = 'go' | 'preload' | 'href';

/** What a sheet of the wall is: where it leads, how the scene names it, and where it hangs. */
interface Hit {
  record: SiloRecord;
  target: SiloTarget;
  facing: SiloFacing;
  index: number;
  below: boolean;
}

export default function Room({ bridge }: { bridge: RoomBridge }) {
  const router = useRouter();
  const content = useSiloContent();
  const { t } = useTranslation('c-rmh-research');
  const { canvas, probe } = bridge;
  const pagerWords = { prev: t('pp-previous', { defaultValue: 'Previous' }), next: t('pp-next', { defaultValue: 'Next' }) };
  const prep = (place: Place): Place => withPager(place, pagerWords, placeCapacity(isPhone() ? PLACE_ROWS_LITE : PLACE_ROWS));

  const sceneRef = useRef<SiloScene | null>(null);
  /** True once the scene exists, so the effects that keep it in step can run. */
  const [up, setUp] = useState(false);
  const searchRef = useRef<SiloSearch>({ active: false, text: '', label: content.sectionName.search });
  const st = useRef({
    phase: 'held' as SiloPhase,
    /** True while the page's own element is what the reader sees. */
    live: true,
    /** The row at the eye (0 is the eye row of the place). */
    row: 0,
    /** The sheet that is out or on its way out; null in the room. */
    target: null as SiloHold | null,
    /** The address of the leaf the scene was last told to hold; null when it was last told to go to a place. */
    targetHref: null as string | null,
    /** The id of the place the scene was last told to show; null before the first. */
    placeId: null as string | null,
    /** The place the scene shows, as published or as hung provisionally: where the sheets are looked up. */
    current: null as Place | null,
    /** The place the room has just left: a late publish of it is not a place to hang. */
    left: null as string | null,
    /** The last place address a leaf was opened from, where Escape on a leaf returns. */
    placeHref: null as string | null,
    /** The history position of the place that address was left at, so closing the leaf steps back to it. */
    placeAt: null as number | null,
    /** The place the reader came to the present place from, by a push, and its history position: where a replaced place falls back to. */
    before: null as { href: string; at: number } | null,
    /** The page that published the place says how to ask again. */
    retry: null as (() => void) | null,
    /** Places the room has seen in full, so a trip back hangs them at once. */
    known: new Map<string, Place>(),
    /** The held sheet's face is a record's own, so its title is known without reading the page. */
    faceReal: false,
    /** Loads a sheet's page ahead once the pointer has rested on it (`DWELL_MS`). */
    dwell: dwell<SiloRecord>(DWELL_MS, (record) => {
      const hit = liveRef.current.find(record.id);
      if (hit) liveRef.current.follow(hit.target, 'preload');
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
    /** A travel to a place was made and the place has not been announced yet. */
    announce: false,
    resolved: true,
    /** The address already written to Lately for this visit, so a sheet is kept once however it settles. */
    kept: null as string | null,
    gateDone: null as (() => void) | null,
    moved: false,
    watch: [] as number[],
    /** The row each history entry was left at. */
    rows: new Map<string, number>(),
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

  /** The route id of an address, or undefined when no route of the microsite draws it. */
  const idOf = (loc: ParsedLocation): string | undefined => {
    const [, raw, found] = router.getMatchedRoutes(loc.pathname);
    return found && !(found.path !== '/' && raw['**']) ? found.id : undefined;
  };
  /** The page in the document is a status page: an unknown address, or a route that failed (Layout.tsx draws it on a sheet). */
  const failed = (): boolean => router.state.matches.some((m) => m._notFound || m.status === 'notFound' || m.status === 'error');
  const keyOf = (loc: ParsedLocation): string => loc.state.__TSR_key ?? loc.href;
  /** The address the document shows: the router's location moves when a navigation starts, this when it commits. */
  const committed = (): ParsedLocation => router.state.resolvedLocation ?? router.state.location;
  /** An address as the room sees it: its route, and its side of a trip. A place route that does not publish is a leaf. */
  const sideFor = (loc: ParsedLocation): { id: string | undefined; row: RoomRoute; side: TripSide } => {
    const id = idOf(loc);
    const row = roomRouteFor(id);
    const side = sideOf(row.key, loc.pathname, loc.search as Record<string, unknown>);
    // A place route whose page is the not-found or error sheet (an unknown field) is a leaf: a sheet to hold, not a place.
    const place = id && PLACES_LIVE.has(id) && !(loc.href === committed().href && failed());
    return { id, row, side: place ? side : { ...side, placeId: null } };
  };
  /** The page in the document is a place the scene draws; its sheet is not a held page. */
  const onPlace = (): boolean => sideFor(committed()).side.placeId !== null;
  const findPaper = (): HTMLElement | null => (pageKey() === 'home' || onPlace() ? null : (root()?.querySelector<HTMLElement>(':scope > main > .rr-paper') ?? null));

  // ── where a sheet leads ──
  /** Follow a target: go there, load it ahead, or say its address. One switch, so the three never disagree. */
  const follow = (target: SiloTarget, how: How): string | null => {
    const run = (href: string, go: () => unknown, preload: () => Promise<unknown>): string => {
      if (how === 'go') void go();
      else if (how === 'preload') void orFallback(preload(), undefined, { source: 'rmh-research:room-preload' });
      return href;
    };
    if (target.kind === 'external') {
      if (how === 'go') window.location.assign(target.href);
      return null;
    }
    if (target.kind === 'paper') {
      const link = paperLink(target.workId);
      if (link?.kind === 'external') {
        if (how === 'go') window.location.assign(link.href);
        return null;
      }
    }
    const o = navOf(target);
    if (!o) return null;
    // A results address spends the indexes' allowances: never loaded ahead. Going is always a push, never a replace.
    const ahead = neverPreload(target) ? () => Promise.resolve() : () => router.preloadRoute(o as never);
    return run(router.buildLocation(o as never).href, () => router.navigate(o as never), ahead);
  };

  /** The sheets under the eye: the place's parents, then the sheets held lately. */
  const backList = () => backEntries(st.current?.back ?? [], content.below);
  const sheetList = (): PlaceSheet[] => st.current?.sheets ?? [];

  /** A sheet of the wall by its record id: one of the place's, or one of the way back. */
  const find = (id: string): Hit | null => {
    const sheets = sheetList();
    const i = sheets.findIndex((s) => s.record.id === id);
    const sheet = sheets[i];
    if (sheet) return { record: sheet.record, target: sheet.target, facing: { kind: 'sheet', id }, index: i, below: false };
    const back = backList();
    const j = back.findIndex((e) => e.record.id === id);
    const entry = back[j];
    return entry ? { record: entry.record, target: entry.target, facing: { kind: 'back', index: j }, index: j, below: true } : null;
  };

  /** The sheet on the wall that leads to an address: the one the reader followed, else the first that leads there. */
  const sheetAt = (address: string): Hit | null => {
    const intent = st.intent;
    const named = intent?.kind === 'sheet' ? find(intent.id) : intent?.kind === 'back' ? (backList()[intent.index] ? find(backList()[intent.index]!.record.id) : null) : null;
    if (named && follow(named.target, 'href') === address) return named;
    for (const s of sheetList()) {
      if (!s.record.blank && follow(s.target, 'href') === address) return find(s.record.id);
    }
    for (const e of backList()) if (follow(e.target, 'href') === address) return find(e.record.id);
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
      reports: w.pageName.reports,
    };
    return names[key] ?? content.siteName;
  };
  const kindFor = (key: PageKey): string => {
    const w = content.words;
    if (key === 'paper' || key === 'reader') return w.paper;
    if (key === 'author') return w.researcher;
    if (key === 'field') return w.field;
    if (key === 'leak' || key === 'optimization' || key === 'psychology' || key === 'rindex') return w.report;
    if (key === 'topic') return t('pp-pl-kind-topic', { defaultValue: 'Topic', ns: 'c-rmh-research' });
    if (key === 'library') return t('pp-pl-kind-library', { defaultValue: 'Library', ns: 'c-rmh-research' });
    if (key === 'sources') return t('pp-pl-kind-sources', { defaultValue: 'Sources', ns: 'c-rmh-research' });
    return '';
  };

  /** What the scene is asked to hold for an address. `title`: the page's own name when it is already drawn. */
  const targetFor = (row: RoomRoute, loc: ParsedLocation, title?: string): SiloHold => {
    const hit = sheetAt(loc.pathname + loc.searchStr);
    const intent = st.intent;
    st.intent = null;
    // The paper's back is the paper the page is on: the theme's own, from the tokens on the probe.
    const cs = getComputedStyle(probe);
    const back = { paper: cs.getPropertyValue('--pp-paper').trim() || cs.backgroundColor, rule: cs.getPropertyValue('--pp-rule').trim() || cs.borderTopColor };
    st.faceReal = !!hit;
    const rect = st.paper ? rectOf(st.paper) : rectOf(probe);
    if (hit) {
      const r = hit.record;
      return { from: hit.facing, row: hit.below ? st.row : rowOfIndex(hit.index), below: hit.below, face: { kind: r.kind, title: r.title, meta: r.meta }, back, rect };
    }
    const said = performance.now() - st.clicked.at < 1500 ? st.clicked.text : '';
    const face = { kind: kindFor(row.key), title: title || said || titleFor(row.key), meta: '' };
    // a typed question leaves from the title sheet
    if (intent?.kind === 'title') return { from: { kind: 'title' }, row: 0, below: false, face, back, rect };
    // anything else hangs in a bare cell of the row at the eye
    return { from: null, row: st.row, below: false, face, back, rect };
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

  /** Hang a place the scene is to show now, and make the way back agree with it. */
  const hang = (place: Place, dir: -1 | 0 | 1, instant: boolean): void => {
    const scene = sceneRef.current;
    if (!scene) return;
    const shown = prep(place);
    st.placeId = shown.id;
    st.current = shown;
    scene.setPlace(shown, { dir, instant });
    scene.setBack(backList().map((e) => e.record));
  };

  /**
   * A travel to a place has landed: focus goes to the page's main (the next Tab starts there) and a polite live region
   * names the place, so a reader who cannot see the wall knows where they are.
   */
  const arrived = (place: Place): void => {
    st.announce = false;
    const host = root();
    if (!host) return;
    document.getElementById('main')?.focus({ preventScroll: true });
    let region = host.querySelector<HTMLElement>(':scope > [data-room-announce]');
    if (!region) {
      region = document.createElement('div');
      region.className = 'pp-vh';
      region.setAttribute('data-room-announce', '');
      region.setAttribute('role', 'status');
      region.setAttribute('aria-live', 'polite');
      host.appendChild(region);
    }
    region.textContent = '';
    // a change of text is what a screen reader reads: the region is cleared first and filled in the next task
    window.setTimeout(() => {
      if (region) region.textContent = place.title;
    }, 50);
  };

  /**
   * A place was published (`usePublishPlace`). The one the scene shows is filled where it hangs; any other, with no
   * trip under way to it, is hung settled (a deep link, a redirect, a page the room was not told about).
   */
  const accept = (published: Published): void => {
    const scene = sceneRef.current;
    const place = published.place;
    st.retry = published.retry;
    if (place.state !== 'loading') st.known.set(place.id, place);
    if (!scene) return;
    if (place.id === st.placeId) {
      const shown = prep(place);
      st.current = shown;
      if (st.announce && place.state !== 'loading') arrived(place);
      scene.fillPlace(place.id, shown.sheets, shown.state, headOf(shown));
      scene.setBack(backList().map((e) => e.record));
      if (st.restore !== null && place.state !== 'loading') {
        const to = st.restore;
        st.restore = null;
        scene.rowBy(to);
      }
      return;
    }
    if (st.left === place.id || st.target) return;
    hang(place, 0, true);
  };

  /**
   * Make the scene agree with the page: a sheet held under a page, no sheet out on a place. `stale`: the scene was
   * holding something else (a Back that came while a trip was under way, a redirect that landed elsewhere), so what it
   * holds is forgotten and the page that is shown is held now, with no trip.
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
      const here = sideFor(committed()).side.placeId;
      if (here && st.placeId !== here) {
        const known = [st.current, bridge.published.current?.place, st.known.get(here)].find((p) => p?.id === here) ?? null;
        if (known) hang(known, 0, true);
        else st.placeId = null;
      }
      return;
    }
    if (!stale && st.phase === 'held' && paper.hasAttribute(LIVE)) return;
    const loc = router.state.location;
    if (stale) st.target = null;
    const now = sideFor(loc);
    const target = st.target ?? targetFor(roomRouteFor(pageKey() === 'status' ? undefined : now.id), loc);
    st.target = target;
    st.targetHref = now.side.address;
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

  /** A leaf's place is kept for its history entry, so a reload or a Forward does not lose where Escape goes. */
  // storage is off: the lobby is the way back (writeJson never throws)
  const siloFromKey = (loc: ParsedLocation): string => `silo-from:${keyOf(loc)}`;
  const remember = (loc: ParsedLocation): void => {
    if (st.placeHref === null) return;
    writeJson(siloFromKey(loc), [st.placeHref, st.placeAt], { storage: 'session' });
  };
  const recall = (loc: ParsedLocation): void => {
    const raw = readJson<[string, number | null] | null>(siloFromKey(loc), null, {
      storage: 'session',
      validate: (v) => {
        if (!Array.isArray(v) || typeof v[0] !== 'string' || !v[0].startsWith(ROOT)) return undefined;
        return [v[0], typeof v[1] === 'number' ? v[1] : null];
      },
    });
    if (raw) {
      st.placeHref = raw[0];
      st.placeAt = raw[1];
    }
  };

  /**
   * Close a leaf: the place it was opened from, else the lobby. When the history entries since that place are only
   * leaves, closing steps back through them, so Back never reopens the sheet that was just closed. Otherwise (a deep
   * link, a reload) the leaf's entry is replaced by the place.
   */
  const goPlace = (): void => {
    st.announce = true;
    const here = router.state.location.state.__TSR_index;
    if (st.placeHref !== null && st.placeAt !== null && typeof here === 'number' && here > st.placeAt) return router.history.go(st.placeAt - here);
    // a library view (the map, the export) belongs to the Library; any other leaf with no place on record to the lobby
    const lib = '/rmh-research/library';
    const parent = router.state.location.pathname === lib ? lib : ROOT;
    void router.navigate({ href: st.placeHref ?? parent, replace: true });
  };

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
  const live = { remember, recall, content, find, follow, targetFor, attach, reconcile, settle, keep, openGate, goPlace, idOf, keyOf, sideFor, accept, hang, titleFor, prep };
  const liveRef = useRef(live);
  liveRef.current = live;

  const api = useMemo<RoomApi>(
    () => ({
      face: (to) => sceneRef.current?.face(to),
      blur: () => sceneRef.current?.blur?.(),
      turnBy: (columns) => sceneRef.current?.turnBy(columns),
      rowBy: (rows) => sceneRef.current?.rowBy(rows),
      setSearch: (search) => {
        searchRef.current = search;
        sceneRef.current?.setSearch(search);
      },
      intend: (to) => {
        st.intent = to;
      },
    }),
    [st],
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
      bridge.sink.current = null;
      scene?.dispose();
      scene = null;
      sceneRef.current = null;
      if (st.paper) unmark(st.paper);
      st.paper = null;
      st.target = null;
      st.placeId = null;
      st.current = null;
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
    };

    const start = async () => {
      if (st.started || st.dropped) return;
      st.started = true;
      st.deferred = false;
      try {
        const mod: { createSiloScene: CreateSiloScene } = await import('./silo-scene');
        if (cancelled) return;
        const now = liveRef.current;
        // The room starts from the page as it is now: behind a sheet it starts holding it, with no trip; on a place it
        // starts settled in the place the page published.
        st.paper = findPaper();
        st.meshOnly = !!st.paper && MESH_ONLY.has(pageKey());
        const loc = router.state.location;
        const hold = st.paper
          ? now.targetFor(roomRouteFor(pageKey() === 'status' ? undefined : now.idOf(loc)), loc, st.paper.querySelector('h1')?.textContent?.trim().slice(0, 140))
          : null;
        const here = now.sideFor(loc).side.placeId;
        const published = bridge.published.current;
        const first = !hold && here && published && published.place.id === here ? now.prep(published.place) : null;
        st.placeId = first?.id ?? null;
        if (first && first.state !== 'loading') st.known.set(first.id, first);
        st.current = first;
        st.retry = published?.retry ?? null;
        if (hold && st.placeHref === null) now.recall(loc);
        let still = motionStill();
        const options: SiloOptions = {
          name: now.content.siteName,
          place: first,
          back: backList().map((e) => e.record),
          palette: readPalette(canvas),
          search: searchRef.current,
          still,
          dir: readDir(),
          lite: isPhone(),
          hold,
          decals: now.content.decals.map(({ id, text }) => ({ id, text })),
          onGo: (record: SiloRecord) => {
            if (record.blank) return;
            const hit = liveRef.current.find(record.id);
            if (!hit) return;
            if (hit.target.kind === 'retry') return st.retry?.();
            st.intent = hit.facing;
            liveRef.current.follow(hit.target, 'go');
          },
          onPhase,
          // The pointer has to rest on a sheet for DWELL_MS before its page is loaded ahead; passing over ten sheets in a
          // second sends nothing, and a reader who asked to save data is never preloaded for.
          onHover: (record) => st.dwell.to(record && !record.blank && !prefersLessData() ? record : null),
          onDecal: (id) => {
            // Light and Motion are switches: the site's own setters, and the paint says the value now in force
            const theme = useThemeStore.getState();
            if (id === 'light') return theme.setStyle(theme.style === 'graphite' ? 'default' : 'graphite');
            if (id === 'motion') return theme.setJellyMotion(theme.jellyMotion === 'still' ? 'lively' : 'still');
            const decal = liveRef.current.content.decals.find((d) => d.id === id);
            if (decal) window.location.assign(decal.href);
          },
          onRow: (n) => {
            st.row = n;
          },
          onSearchRequest: () => bridge.home.current?.openSearch(),
          onDismiss: () => {
            // beside a leaf on its way or held the wall means its place; in the place it lets go of the title sheet's
            // search, and so does the scene itself as a trip begins (the question typed there is on its way)
            if (st.target && st.phase !== 'room') return liveRef.current.goPlace();
            bridge.home.current?.cancelSearch();
            // The scene asks from inside a click, a wheel tick or a drag and goes on with it once the title sheet
            // is let go. React's state lands later, so the scene is told now.
            scene?.setSearch({ ...searchRef.current, active: false });
          },
          onFirstFrame: () => {
            if (cancelled) return;
            // A room that comes after the document was given to the reader takes over only if they have not begun on it.
            const page = root()?.querySelector('.silo-page, .pp-place');
            // (a place's document waits out of sight while the room starts, so only a reader who has reached into it counts)
            const mode = bridge.mode();
            if ((mode === 'flat' || (mode === 'pending' && pageKey() !== 'home')) && page && (window.scrollY > 0 || page.contains(document.activeElement))) return drop();
            window.clearTimeout(firstFrame);
            root()?.setAttribute('data-room', 'scene');
            bridge.setMode('scene');
          },
          onLost: drop,
        };
        scene = mod.createSiloScene(canvas, options);
        sceneRef.current = scene;
        bridge.sink.current = (p) => liveRef.current.accept(p);
        st.target = hold;
        st.targetHref = hold ? now.sideFor(loc).side.address : null;
        st.phase = hold ? 'held' : 'room';
        st.live = !!hold;
        bridge.setPhase(st.phase);
        if (st.paper) {
          scene.setSheetElement(st.meshOnly ? null : st.paper);
          mark(st.paper, 'held', true);
        }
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
        // A place that was published while the scene was loading and is not the one it started in is hung now.
        if (published && !first && !hold) liveRef.current.accept(published);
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
      const a = now.sideFor(from);
      const b = now.sideFor(to);
      const row = b.row;
      const trip = tripBetween(a.side, row, b.side, st.phase, { leaf: st.targetHref, placeId: st.placeId });
      // a filter, a page number, an anchor: the same sheet
      if (trip.act === 'none' && to.pathname === from.pathname) return;
      const fromIndex = from.state.__TSR_index;
      const pushed = typeof fromIndex === 'number' && typeof to.state.__TSR_index === 'number' && to.state.__TSR_index > fromIndex;
      // the same history entry, written over (a DOI typed in a search goes to the paper by `replace`): that place is gone
      // from the history, so it is not one to return to
      const replaced = typeof fromIndex === 'number' && to.state.__TSR_index === fromIndex;
      const fromPlace = classifyAddress(from.pathname, from.search as Record<string, unknown>)?.kind === 'place';
      if (b.side.placeId === null && fromPlace && replaced) {
        // fall back to the place that was before it, else the lobby
        st.placeHref = st.before?.href ?? null;
        st.placeAt = st.before?.at ?? null;
      } else if (b.side.placeId === null && fromPlace) {
        // a leaf opened from a place returns to that place
        st.placeHref = from.pathname + from.searchStr;
        st.placeAt = typeof fromIndex === 'number' ? fromIndex : null;
      } else if (b.side.placeId === null && st.placeHref === null) {
        recall(to);
      } else if (b.side.placeId !== null) {
        // a place was reached again, by Back or by a sheet of the wall: no leaf is open over a place the history can step back to
        st.placeAt = null;
        st.placeHref = null;
        st.before = fromPlace && pushed && typeof fromIndex === 'number' ? { href: from.pathname + from.searchStr, at: fromIndex } : replaced ? st.before : null;
      }
      if (trip.storeLevel) st.rows.set(now.keyOf(from), st.row);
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
      if (trip.act === 'travel' && b.side.placeId) {
        const id = b.side.placeId;
        const was = st.placeId ?? a.side.address;
        const dir = tripDir(rankOf(was), rankOf(id));
        // the sheet the reader clicked names the provisional place
        const hit = st.intent && (st.intent.kind === 'sheet' || st.intent.kind === 'back') ? now.find(st.intent.kind === 'sheet' ? st.intent.id : (backEntries(st.current?.back ?? [], now.content.below)[st.intent.index]?.record.id ?? '')) : null;
        const said = performance.now() - st.clicked.at < 1500 ? st.clicked.text : '';
        // a place the page still holds published (a Back that cancelled the trip out of it) is as known as one seen before
        const live = bridge.published.current?.place;
        const known = st.known.get(id) ?? (live?.id === id && live.state !== 'loading' ? live : undefined);
        st.announce = true;
        const place: Place = known ?? { id, title: hit?.record.title || said || now.titleFor(row.key), line: '', back: [], sheets: [], state: 'loading', rank: rankOf(id) };
        st.intent = null;
        st.left = st.placeId;
        st.restore = st.rows.get(now.keyOf(to)) ?? null;
        if (st.target) now.openGate();
        st.target = null;
        st.targetHref = null;
        st.row = 0;
        st.retry = null;
        now.hang(place, dir, false);
        return;
      }
      if (trip.act === 'release') {
        st.target = null;
        st.targetHref = null;
        st.restore = st.rows.get(now.keyOf(to)) ?? null;
        now.openGate();
        scene.release();
        return;
      }
      if (trip.act === 'hold') {
        st.target = now.targetFor(row, to);
        st.targetHref = b.side.address;
        now.openGate();
        scene.hold(st.target);
      }
    };

    const resolved = (e: { toLocation: ParsedLocation }): void => {
      if (!inRoom(e.toLocation.pathname)) return;
      st.resolved = true;
      st.left = null;
      const now = liveRef.current;
      const row = roomRouteFor(router.state.matches.at(-1)?.routeId);
      if (!scene) return;
      now.attach();
      const seq = st.seq;
      const at = now.sideFor(e.toLocation).side;
      // The scene holds something other than the page that resolved (a Back that came while a trip was under way, a
      // redirect that landed elsewhere): it is put right at once, before the sheet is shown.
      if (staleTarget(st.targetHref, at.address, row.key, { targetPlaceId: st.placeId, resolvedPlaceId: at.placeId })) return now.reconcile(true);
      if (!st.paper) {
        // a place: whatever was out is on its way back, or is put back now. A sheet still out or on its way (a leaf
        // queued behind the one returning) is not the page, whether or not the room remembers asking for it.
        if (st.target || st.phase !== 'room') now.reconcile();
        return;
      }
      now.remember(e.toLocation);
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

    // ── the page's own ways back ──
    const onKey = (e: KeyboardEvent): void => {
      if (e.key !== 'Escape' || e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || !scene) return;
      const target = e.target instanceof Element ? e.target : null;
      const modal = document.querySelector('[role="dialog"], [role="alertdialog"], dialog[open], [aria-modal="true"]');
      if (!st.paper) {
        if (searchRef.current.active || modal || target?.closest(BUSY)) return;
        // a leaf on its way (its route has not come, so its page is not in the document yet): Escape calls it off
        if (st.target) {
          e.preventDefault();
          liveRef.current.goPlace();
          return;
        }
        // in a place with nothing out: to its parent. The title sheet's search takes the key first (TypeAnywhere).
        const parent = st.current?.back[0];
        if (st.phase !== 'room' || !parent) return;
        e.preventDefault();
        void router.navigate({ href: parent.href });
        return;
      }
      // long work is not left by a stray key: never from a field, a dialog or a menu. The reader leaves unless one of its
      // tools is open (`data-rd-tool-open`, set by the reader while a panel, a search or a picker is up).
      // a leaf still turning in (the page may already be in the document, the sheet not yet held): Escape calls it off
      if (st.target && st.phase !== 'held' && st.phase !== 'room' && !modal) {
        e.preventDefault();
        liveRef.current.goPlace();
        return;
      }
      if (st.phase !== 'held' || (pageKey() === 'reader' && st.paper.querySelector('[data-rd-tool-open]'))) return;
      // an open disclosure (Cite) takes the key to close itself
      if (target?.closest('[aria-expanded="true"]')) return;
      if (target?.closest(BUSY) || modal) return;
      e.preventDefault();
      liveRef.current.goPlace();
    };
    const onClick = (e: MouseEvent): void => {
      const a = e.target instanceof Element ? e.target.closest('a') : null;
      if (a && root()?.contains(a)) st.clicked = { text: (a.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 140), at: performance.now() };
    };
    // A press in the room takes focus off a mirrored sheet that a key had brought into sight, but not off the field.
    const onDown = (): void => {
      const at = document.activeElement;
      if (at instanceof HTMLElement && !at.closest('[data-ask]') && at.closest('.silo-page, .pp-place')) at.blur();
    };
    window.addEventListener('keydown', onKey);
    document.addEventListener('click', onClick, true);
    canvas.addEventListener('pointerdown', onDown);

    // On a phone behind a page the scene waits for the first leave: the page is what was asked for.
    st.deferred = isPhone() && pageKey() !== 'home' && !onPlace();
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
  const { below, siteName, decals } = content;
  const belowKey = JSON.stringify(below.map((e) => e.record));
  const decalKey = JSON.stringify(decals.map(({ id, text }) => ({ id, text })));
  useEffect(() => {
    if (up) sceneRef.current?.setBack(backEntries(st.current?.back ?? [], liveRef.current.content.below).map((e) => e.record));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [up, belowKey]);
  useEffect(() => {
    if (up) sceneRef.current?.setName(siteName);
  }, [up, siteName]);
  useEffect(() => {
    if (up) sceneRef.current?.setDecals(JSON.parse(decalKey) as { id: 'light' | 'motion' | 'account' | 'studio'; text: string }[]);
  }, [up, decalKey]);

  return null;
}
