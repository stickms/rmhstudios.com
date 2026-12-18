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
 *  - `level`: the level of the room at the eye, 0 to 6, for the home document.
 *  - `echo`: the list pages the wall repeats (silo-content.ts).
 *
 * Cost: no frame loop. One capability read at mount (a throwaway WebGL context, lib/low-end.ts), one timer, and one
 * router subscription that moves focus to the page after a navigation while the room is not running.
 */
import { createContext, useContext, useEffect, useMemo, useRef, useState, type ComponentType, type ReactNode } from 'react';
import { useRouter } from '@tanstack/react-router';
import { detectSoftRender, isLowEndCapability } from '@/lib/low-end';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import type { SiloFacing, SiloSearch } from './silo-types';

/** Where the sheet is: on the wall (`room`), on its way, or held in front of the reader. */
export type RoomPhase = 'room' | 'leaving' | 'turning' | 'arriving' | 'held';
export type RoomMode = 'pending' | 'flat' | 'scene';

/** The list pages the wall repeats: the last question, the last field and the last researcher opened. */
export interface RoomEcho {
  search: (ResearchSearch & { q: string }) | null;
  field: string | null;
  author: string | null;
}

/** What the room does for the home document. null until the room runs. */
export interface RoomApi {
  /** Turn the room to a sheet the keyboard reached. */
  face(to: SiloFacing): void;
  turnBy(columns: number): void;
  setLevel(level: number): void;
  setSearch(search: SiloSearch): void;
  /** The sheet the reader is about to follow, so the trip starts from that one. */
  intend(to: SiloFacing | null): void;
}

/** What the home document does for the room: the blank sheet was clicked, or the wall was. */
export interface RoomHome {
  openSearch(): void;
  cancelSearch(): void;
}

export interface RoomState {
  phase: RoomPhase;
  mode: RoomMode;
  level: number;
  echo: RoomEcho;
  api: RoomApi | null;
  /** The home document registers itself here while it is mounted. */
  home: { current: RoomHome | null };
}

/** What Room.tsx is handed: the elements to draw in and measure, and the provider's state to write. */
export interface RoomBridge {
  canvas: HTMLCanvasElement;
  /** An empty box with the width and place of a sheet, for the first trip from the room, when no sheet is laid out yet. */
  probe: HTMLElement;
  home: { current: RoomHome | null };
  /** The mode as last written, for a callback that outlives a render. */
  mode(): RoomMode;
  setPhase(phase: RoomPhase): void;
  setMode(mode: RoomMode): void;
  setLevel(level: number): void;
  setEcho(next: (was: RoomEcho) => RoomEcho): void;
  setApi(api: RoomApi | null): void;
}

const NO_ECHO: RoomEcho = { search: null, field: null, author: null };
const NO_HOME: { current: RoomHome | null } = { current: null };

export const RoomContext = createContext<RoomState>({ phase: 'held', mode: 'pending', level: 0, echo: NO_ECHO, api: null, home: NO_HOME });

export function useRoom(): RoomState {
  return useContext(RoomContext);
}

const Slot = createContext<{ canvas: (el: HTMLCanvasElement | null) => void; probe: (el: HTMLDivElement | null) => void; room: ReactNode } | null>(null);

/** How long the home document waits out of sight for the room's first frame. silo.css has the same wait, in CSS. */
export const FIRST_FRAME_MS = 4500;

const onHome = (el: Element | null): boolean => el?.closest('.rr')?.getAttribute('data-rr-page') === 'home';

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
  const [level, setLevel] = useState(0);
  const [echo, setEcho] = useState<RoomEcho>(NO_ECHO);
  const [api, setApi] = useState<RoomApi | null>(null);
  const [els, setEls] = useState<{ canvas: HTMLCanvasElement | null; probe: HTMLElement | null }>({ canvas: null, probe: null });
  const [Room, setRoom] = useState<ComponentType<{ bridge: RoomBridge }> | null>(null);
  const home = useRef<RoomHome | null>(null);
  const modeRef = useRef<RoomMode>('pending');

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
    if (onHome(canvas)) start();
    else idle = ric ? window.requestIdleCallback(start, { timeout: 2000 }) : window.setTimeout(start, 800);
    // Home with no first frame in time: the document is the page. A room that arrives later may still take over
    // (Room.tsx). Behind a page nothing waits on the room, so there is nothing to give up.
    const late = window.setTimeout(() => {
      if (modeRef.current === 'pending' && onHome(canvas)) setMode('flat');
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
        ? { canvas: els.canvas, probe: els.probe, home, mode: () => modeRef.current, setPhase, setMode, setLevel, setEcho, setApi }
        : null,
    [els.canvas, els.probe, setMode],
  );
  const state = useMemo<RoomState>(() => ({ phase, mode, level, echo, api, home }), [phase, mode, level, echo, api]);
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
  return (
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
  );
}
