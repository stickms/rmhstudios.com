/**
 * The tape's state, for everything that follows it without being inside `useTape`: the shader ink's phase, the 3D
 * scenes' cameras, the bottom bar. A plain module store, written by `useTape` on every tape
 * update (a native scroll event, a resize) and read through `get()` inside a frame callback or through
 * `useTapeState` in a component. Client only: on the server it holds its initial values and nothing writes it.
 */
import { useSyncExternalStore } from 'react';

export interface StackState {
  /** How far through the stack's run the tape is, 0 to 1. */
  p: number;
  /** The index of the item on the reading line. */
  current: number;
  /** The item on the reading line as a fraction, whole at each item's stop. */
  at: number;
  /** True while the stack's frame is pinned (the tape is inside its run). */
  pinned: boolean;
}

/** One chapter of a tape that has them (the journey), measured in logical px. */
export interface ChapterState {
  id: string;
  /** The address that names the chapter ("/rmh-capital/deals"). */
  path: string;
  /** The chapter's name, as the top bar and the menu print it. */
  label: string;
  /** Where the chapter begins and ends on the tape (logical px from the track's inline start). */
  start: number;
  end: number;
}

/** One panel of the tape (logical px). */
export interface MapBlock {
  start: number;
  width: number;
  /** The ground the panel shows: its own tone, or its chapter's where it paints none. */
  tone: 'paper' | 'tint' | 'deep';
  /** A stack (drawn taller: it holds a vertical run), an axis break (drawn as a gap) or any other panel. */
  kind: 'panel' | 'stack' | 'break';
}

/** The whole tape measured: re-measured with the engine, a new object only when it changes. */
export interface TapeMap {
  /** The track's length (the farthest position plus one screen), logical px. */
  length: number;
  /** The screen's width (the scroller's), px. */
  viewport: number;
  /** The marker's offset from the screen's inline start, px. */
  mark: number;
  blocks: MapBlock[];
  /** The stops, as tape positions (logical px): the marker stands at `stop + mark` on arrival. */
  stops: number[];
}

export interface TapeState {
  /** The tape's logical position in px (0 at the start, under RTL too). */
  pos: number;
  /** The farthest the tape can travel, in px. */
  max: number;
  /** pos / max, 0 to 1 (0 when the page does not scroll). */
  progress: number;
  /** The scroller's width in px. */
  viewport: number;
  /** True while a wheel, key or rail move is still easing. */
  moving: boolean;
  /** True once the marker is over the end panel. */
  atEnd: boolean;
  /** Each stack on the page, by its id. */
  stacks: Record<string, StackState>;
  /**
   * The id of the chapter under the marker; '' on a tape without chapters. Optional so a hand-made state (a still,
   * a test) need not name it; the store always holds it.
   */
  chapter?: string;
  /** The tape's chapters in order; empty on a tape without chapters (every page but the journey). */
  chapters?: ChapterState[];
  /** The tape to scale (blocks and stops); undefined until the tape is measured. */
  map?: TapeMap;
  /** What the rail's flag reads at the marker. */
  readout?: string;
  /** The stop the tape is at, counted from 1, and how many there are (0 before the tape is measured). */
  stop?: number;
  stopCount?: number;
  /**
   * Every place the tape rests at, in logical px from the start, sorted: the places Forward visits one after the other
   * (`stop` counts them from 1 and `stopCount` is its length). A press on the bar's track or the release of a drag
   * settles at the one nearest to where it landed (`nearestStop(rests, at)` from tape-math, or `controls.nearest`).
   * A new array only when the tape is measured again.
   */
  rests?: number[];
  /** The ground under the middle of the screen: the bars take its tone. */
  ground?: 'paper' | 'deep';
}

const INITIAL: TapeState = {
  pos: 0,
  max: 0,
  progress: 0,
  viewport: 0,
  moving: false,
  atEnd: false,
  stacks: {},
  chapter: '',
  chapters: [],
  map: undefined,
  readout: '',
  stop: 1,
  stopCount: 0,
  rests: [],
  ground: 'paper',
};

/**
 * The journey's travel, for links: `CapLink` offers it a click on a chapter's address. `to(path, hash)` eases the
 * mounted journey to that chapter (or to the element `hash` names inside it), changes the address once it arrives
 * and answers true; it answers false when no mounted tape has that chapter, and the link navigates as usual. Set by
 * the tape that has chapters while it is mounted; null otherwise.
 */
export const chapterTravel: { to: ((path: string, hash?: string) => boolean) | null } = { to: null };

let state: TapeState = INITIAL;
const listeners = new Set<(s: TapeState) => void>();

export const tapeStore = {
  get(): TapeState {
    return state;
  },
  set(patch: Partial<TapeState>): void {
    state = { ...state, ...patch };
    for (const fn of listeners) fn(state);
  },
  /** Back to the initial values: a page's tape calls it when it unmounts. */
  reset(): void {
    state = INITIAL;
    for (const fn of listeners) fn(state);
  },
  subscribe(fn: (s: TapeState) => void): () => void {
    listeners.add(fn);
    return () => {
      listeners.delete(fn);
    };
  },
};

/** A slice of the tape's state in a component. Select a primitive (or a stable object) so it re-renders rarely. */
export function useTapeState<T>(select: (s: TapeState) => T): T {
  return useSyncExternalStore(
    tapeStore.subscribe,
    () => select(state),
    () => select(INITIAL),
  );
}
