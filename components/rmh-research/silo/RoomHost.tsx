/**
 * The room's slot in the Research layout (Layout.tsx): the provider that keeps one room alive for every page of the
 * microsite, the canvas it draws on, and the context that says where the current sheet is.
 *
 * This file is in the layout's entry, so it stays small: it decides whether this browser gets the room at all, and
 * if so loads Room.tsx, which loads the scene and three.js. Everything the room does is in Room.tsx.
 *
 *  - `phase`: where the travelling sheet is. `held` is what the server sends and what stays without the room: the
 *    page is a sheet in flow on the room's ground. The layout writes it on `.rr[data-room-phase]`.
 *  - `mode`: `pending` until it is known whether the room will run, then `scene` (it drew its first frame) or `flat`
 *    (no WebGL, WebGL in software, a weak device, a lost context, a chunk that did not load, or no first frame in
 *    time). The layout writes `scene` and `flat` on `.rr[data-room]`; silo.css keeps the home document out of sight
 *    while the attribute is absent, and room.css keeps a sheet out of sight in `scene` until the scene says it is
 *    the live one (`[data-silo-live]`).
 *  - `place`: the list the wall shows, as the page that draws it published it (`usePublishPlace`, below).
 *  - `stack`: the last place a list page published in full, kept after that page has gone, so a leaf opened from it
 *    knows the sheets it hangs among (paper/StackNav.tsx). A ref: reading it never renders.
 *
 * Publishing a place (the contract of every list page, `usePublishPlace(place, retry?)`). A list page builds a `Place`
 * (silo/place.ts, silo-types.ts) from its data, whether the data has come yet or not, and gives it to the hook on every
 * render; the hook sends it when its content changes. `place.id` is `placeIdOf(pathname, search)`, the same string the
 * router side computes, and `state` is `loading` (the sheets are blanks), `ready`, `failed` or `empty` (one sheet that
 * says so). The room hangs the place when the reader travels to it, fills it where it hangs when its data arrives
 * (no second fall), and hangs it settled when the page was opened by its address. `retry` runs when the single sheet of
 * a failed place is clicked. The page unmounting says nothing: the next list page publishes its own.
 *
 * `TypeAnywhere` (loaded lazily, only with the room running) is the one search input of the room: typing anywhere in a
 * place brings the title sheet to the reader as the search sheet.
 *
 * Cost: no frame loop. One capability read at mount (a throwaway WebGL context, lib/low-end.ts), one timer, and one
 * router subscription that moves focus to the page after a navigation while the room is not running.
 */
import { createContext, lazy, Suspense, useCallback, useContext, useEffect, useMemo, useRef, useState, type ComponentType, type ReactNode } from 'react';
import { useRouter } from '@tanstack/react-router';
import { detectSoftRender, isLowEndCapability } from '@/lib/low-end';
import type { Place, SiloFacing, SiloSearch } from './silo-types';

const TypeAnywhere = lazy(() => import('./TypeAnywhere'));

/** Where the sheet is: on the wall (`room`), on its way, or held in front of the reader. */
export type RoomPhase = 'room' | 'leaving' | 'turning' | 'arriving' | 'held';
export type RoomMode = 'pending' | 'flat' | 'scene';

/** What the room does for the home document. null until the room runs. */
export interface RoomApi {
  /** Turn the room to a sheet the keyboard reached. */
  face(to: SiloFacing): void;
  /** The keyboard left that sheet. */
  blur?(): void;
  turnBy(columns: number): void;
  /** Move the view by rows of the place (the keyboard). */
  rowBy(rows: number): void;
  setSearch(search: SiloSearch): void;
  /** The sheet the reader is about to follow, so the trip starts from that one. */
  intend(to: SiloFacing | null): void;
}

/** What the search input does for the room: the title sheet was clicked, or the wall was. */
export interface RoomHome {
  openSearch(): void;
  cancelSearch(): void;
}

export interface RoomState {
  phase: RoomPhase;
  mode: RoomMode;
  /** The place last published by a list page, or null (a leaf is open, or no list page has mounted). */
  place: Place | null;
  /** Publish a place (`usePublishPlace`); null when the list page goes. */
  publish(place: Place | null, retry?: (() => void) | null): void;
  /** The last place published with its sheets in hand (`ready`); a leaf's stack is read from it. */
  stack: { current: Place | null };
  api: RoomApi | null;
  /** The search input registers itself here while it is mounted. */
  home: { current: RoomHome | null };
}

/** The place a list page published and the way to ask again, kept for a room that starts after the page did. */
export interface Published {
  place: Place;
  retry: (() => void) | null;
}

/** What Room.tsx is handed: the elements to draw in and measure, and the provider's state to write. */
export interface RoomBridge {
  canvas: HTMLCanvasElement;
  /** An empty box with the width and place of a sheet, for the first trip from the room, when no sheet is laid out yet. */
  probe: HTMLElement;
  home: { current: RoomHome | null };
  /** What a list page published last, and where the room listens for the next. */
  published: { current: Published | null };
  sink: { current: ((published: Published) => void) | null };
  /** The mode as last written, for a callback that outlives a render. */
  mode(): RoomMode;
  setPhase(phase: RoomPhase): void;
  setMode(mode: RoomMode): void;
  setApi(api: RoomApi | null): void;
}

const NO_STACK: { current: Place | null } = { current: null };
const NO_HOME: { current: RoomHome | null } = { current: null };

export const RoomContext = createContext<RoomState>({ phase: 'held', mode: 'pending', place: null, publish: () => {}, stack: NO_STACK, api: null, home: NO_HOME });

export function useRoom(): RoomState {
  return useContext(RoomContext);
}

/**
 * Publish the place a list page draws (see the contract in the header). Call it with the place built from the page's
 * data on every render; it sends when the place's content changes. Rendering `PlaceSheet` (paper/PlaceSheet.tsx) does
 * this, so a page that renders it never calls the hook itself.
 */
export function usePublishPlace(place: Place | null, retry?: () => void): void {
  const { publish } = useRoom();
  const key = place ? JSON.stringify(place) : '';
  const retryRef = useRef(retry);
  retryRef.current = retry;
  useEffect(() => {
    if (!key) return;
    publish(JSON.parse(key) as Place, () => retryRef.current?.());
    // `key` is the place's content.
  }, [key, publish]);
  useEffect(() => () => publish(null), [publish]);
}

const Slot = createContext<{ canvas: (el: HTMLCanvasElement | null) => void; probe: (el: HTMLDivElement | null) => void; room: ReactNode } | null>(null);

/** How long the home document waits out of sight for the room's first frame. silo.css has the same wait, in CSS. */
export const FIRST_FRAME_MS = 4500;

const onHome = (el: Element | null): boolean => el?.closest('.rr')?.getAttribute('data-rr-page') === 'home';
/** The page is the room's own (home, or a list the wall draws): the room starts at once and the document waits for it. */
const onWall = (el: Element | null): boolean => {
  const rr = el?.closest('.rr');
  return !!rr && (rr.getAttribute('data-rr-page') === 'home' || rr.hasAttribute('data-rr-place'));
};

/**
 * Printable keys typed before TypeAnywhere (loaded on demand) is listening, kept from the first paint so none is lost,
 * and replayed by it once it is (a few words a second is a fast typist; the chunk comes in well under that, but the
 * dev server and a slow phone do not). `live` is set by TypeAnywhere when its own listener is up; `text` is what was
 * typed and `enter` whether Enter followed.
 */
export const earlyKeys = { text: '', enter: false, live: false, at: 0 };
const EARLY_MAX = 200;
const takeEarly = (e: KeyboardEvent, mode: RoomMode): void => {
  if (earlyKeys.live || mode === 'flat' || e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return;
  // only where the room takes keys: the lobby and the places, never a paper or another leaf
  const rr = document.querySelector('.rr');
  if (!rr || !(rr.getAttribute('data-rr-page') === 'home' || rr.hasAttribute('data-rr-place'))) return;
  const target = e.target instanceof Element ? e.target : null;
  if (target?.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="dialog"], [role="alertdialog"], dialog, [role="menu"], [role="listbox"]')) return;
  const now = Date.now();
  // keys from a long while ago belong to nobody
  if (now - earlyKeys.at > 8000) {
    earlyKeys.text = '';
    earlyKeys.enter = false;
  }
  if (e.key.length === 1 && e.key !== ' ' && e.key !== '/' && !earlyKeys.enter && earlyKeys.text.length < EARLY_MAX) {
    earlyKeys.text += e.key;
    earlyKeys.at = now;
  } else if (e.key === 'Enter' && earlyKeys.text) {
    earlyKeys.enter = true;
    earlyKeys.at = now;
  }
};

/** Keeps the room for as long as the layout is mounted: every page of the microsite, and no other. */
const canvasIds = new WeakMap<HTMLCanvasElement, number>();
let canvasCount = 0;
function canvasId(canvas: HTMLCanvasElement): number {
  let id = canvasIds.get(canvas);
  if (id === undefined) canvasIds.set(canvas, (id = ++canvasCount));
  return id;
}

export function RoomProvider({ children }: { children: ReactNode }) {
  const [phase, setPhase] = useState<RoomPhase>('held');
  const [mode, setModeState] = useState<RoomMode>('pending');
  const [place, setPlaceState] = useState<Place | null>(null);
  const stack = useRef<Place | null>(null);
  const [api, setApi] = useState<RoomApi | null>(null);
  const [els, setEls] = useState<{ canvas: HTMLCanvasElement | null; probe: HTMLElement | null }>({ canvas: null, probe: null });
  const [Room, setRoom] = useState<ComponentType<{ bridge: RoomBridge }> | null>(null);
  const home = useRef<RoomHome | null>(null);
  const modeRef = useRef<RoomMode>('pending');
  const published = useRef<Published | null>(null);
  const sink = useRef<((published: Published) => void) | null>(null);
  const publish = useCallback((next: Place | null, retry?: (() => void) | null) => {
    published.current = next ? { place: next, retry: retry ?? null } : null;
    if (next && next.state === 'ready') stack.current = next;
    setPlaceState((was) => (was === next ? was : next));
    if (published.current) sink.current?.(published.current);
  }, []);

  const setMode = useMemo(
    () => (next: RoomMode) => {
      modeRef.current = next;
      setModeState(next);
    },
    [],
  );

  useEffect(() => {
    const canvas = els.canvas;
    if (!canvas) return;
    // The weakest devices keep the document. That read is free, so it is made at once.
    if (isLowEndCapability()) return setMode('flat');
    let gone = false;
    const start = () => {
      if (gone) return;
      // So do a browser with no WebGL and one that draws it in software; the site remembers a software renderer for
      // later visits (lib/low-end.ts), and asking here gives the first visit the same page.
      if (detectSoftRender()) return setMode('flat');
      import('./Room').then(
        (m) => {
          if (!gone) setRoom(() => m.default);
        },
        () => {
          if (!gone) setMode('flat');
        },
      );
    };
    // On home the room is the page, so it starts now. Behind a page it waits for the browser to be idle.
    let idle = 0;
    const ric = typeof window.requestIdleCallback === 'function';
    if (onWall(canvas)) start();
    else idle = ric ? window.requestIdleCallback(start, { timeout: 2000 }) : window.setTimeout(start, 800);
    // Home with no first frame in time: the document is the page. A room that arrives later may still take over
    // (Room.tsx). Behind a page nothing waits on the room, so there is nothing to give up.
    const late = window.setTimeout(() => {
      if (modeRef.current === 'pending' && onWall(canvas)) setMode('flat');
    }, FIRST_FRAME_MS);
    return () => {
      gone = true;
      if (idle) {
        if (ric) window.cancelIdleCallback(idle);
        else window.clearTimeout(idle);
      }
      window.clearTimeout(late);
    };
  }, [els.canvas, setMode]);

  // Keys typed before the room's search input is up are kept for it (`earlyKeys`).
  useEffect(() => {
    earlyKeys.live = false;
    const onKey = (e: KeyboardEvent) => takeEarly(e, modeRef.current);
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // Without the room nothing else moves focus: after a navigation to another page of the microsite it goes to the
  // page, as it does when a sheet lands (Room.tsx), and never on first load. With the room running, Room.tsx does it
  // when the sheet is held.
  const router = useRouter();
  useEffect(
    () =>
      router.subscribe('onResolved', ({ fromLocation, toLocation }) => {
        if (modeRef.current === 'scene' || !fromLocation || fromLocation.pathname === toLocation.pathname) return;
        const main = document.getElementById('main');
        // home with the room still on its way keeps its own focus (the room takes keys there)
        if (!main || (modeRef.current === 'pending' && onHome(main))) return;
        main.focus({ preventScroll: true });
      }),
    [router],
  );

  const bridge = useMemo<RoomBridge | null>(
    () =>
      els.canvas && els.probe
        ? { canvas: els.canvas, probe: els.probe, home, published, sink, mode: () => modeRef.current, setPhase, setMode, setApi }
        : null,
    [els.canvas, els.probe, setMode],
  );
  const state = useMemo<RoomState>(() => ({ phase, mode, place, publish, stack, api, home }), [phase, mode, place, publish, api]);
  // The slots keep the element they were last given. React takes a ref away (null) when a boundary above hides this
  // subtree for a moment (a page's chunk on its way, the not-found page), and the same elements come back: letting
  // go of them there would end the room and start a second one on a canvas whose context is already spent.
  const refs = useMemo(
    () => ({
      canvas: (canvas: HTMLCanvasElement | null) => {
        if (canvas) setEls((was) => (was.canvas === canvas ? was : { ...was, canvas }));
      },
      probe: (probe: HTMLDivElement | null) => {
        if (probe) setEls((was) => (was.probe === probe ? was : { ...was, probe }));
      },
    }),
    [],
  );
  // One room to one canvas: a canvas that really is new (this subtree was taken down and built again) gets its own.
  const slot = useMemo(
    () => ({ ...refs, room: Room && bridge ? <Room key={canvasId(bridge.canvas)} bridge={bridge} /> : null }),
    [refs, Room, bridge],
  );

  return (
    <RoomContext.Provider value={state}>
      <Slot.Provider value={slot}>{children}</Slot.Provider>
    </RoomContext.Provider>
  );
}

/** The positioned element the room draws in, behind every sheet. It takes no room in the layout. */
export function RoomHost() {
  const slot = useContext(Slot);
  const { mode } = useRoom();
  return (
    <>
      <div className="room-host" aria-hidden="true" data-rr-noprint="">
        {slot ? (
          <>
            <canvas
              ref={slot.canvas}
              className="silo-canvas"
              // A press in the room does not take focus from the search field: after a tap the browser's own mouse
              // events arrive late and would close the blank sheet the tap had just opened. The scene reports what
              // was pressed.
              onMouseDown={(e) => e.preventDefault()}
            />
            <div ref={slot.probe} className="room-probe" />
            {slot.room}
          </>
        ) : null}
      </div>
      {mode === 'scene' ? (
        <Suspense fallback={null}>
          <TypeAnywhere />
        </Suspense>
      ) : null}
    </>
  );
}
