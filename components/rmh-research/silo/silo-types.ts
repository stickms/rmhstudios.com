/**
 * The silo: the contract between the scene (silo-scene.ts, three.js, loaded lazily) and the page
 * around it (Room.tsx). This file imports no value, so either side can read it without pulling
 * the other in. (Type-only: `SiloTarget` comes from silo-data.ts.)
 *
 * The page owns words, data, routing and the search text. The scene owns the picture, the camera
 * and the pointer. Text reaches the scene already translated.
 */

import type { SiloTarget } from './silo-data';

export type SiloRecord = {
  /** Stable and unique across every section. */
  id: string;
  /** The small label at the head of the sheet, already translated ("Paper", "Researcher", "Field"). */
  kind: string;
  title: string;
  /** One line under the title: authors, year, venue. May be empty. */
  meta: string;
  /** A short second line on the small sheet. */
  note?: string;
  /** Every record opens by `onGo`: the page navigates, and the sheet travels when the page asks with `hold`. */
  open: 'go';
  /** The face is the name large with its line under it (a place on the lobby's wall), not a record's small sheet. */
  large?: true;
  /** Paper only: a place that is on its way (`drawBlank`). */
  blank?: true;
};

/** A word painted on the concrete beside the site's name. A click reports `onDecal`. Four at most. */
export type SiloDecal = { id: 'light' | 'motion' | 'account' | 'studio'; text: string };

/**
 * A sheet for the room to turn to without opening it: a sheet of the place (by record id), the title sheet straight
 * ahead, a sheet of the way back (the row under the eye, seen by looking down) or a painted word.
 */
export type SiloFacing =
  | { kind: 'sheet'; id: string }
  | { kind: 'title' }
  | { kind: 'back'; index: number }
  | { kind: 'decal'; id: SiloDecal['id'] };

/**
 * Where a travelling sheet is. `room`: no sheet is out. `leaving`: one is lifting off the wall. `turning`: it is
 * turning toward edge-on. `arriving`: from edge-on to the held pose. `held`: it covers its rectangle and the page is
 * the document. A sheet going back to the wall reports the same phases in the other order.
 */
export type SiloPhase = 'room' | 'leaving' | 'turning' | 'arriving' | 'held';

/**
 * A rectangle in CSS pixels, measured from the top left of the viewport, as `getBoundingClientRect` gives it for
 * an element that has no transform. It may be taller than the window and may start above it (a scrolled page).
 */
export type SiloRect = { x: number; y: number; width: number; height: number };

/** What a guest sheet shows on the wall: the same three lines as a record. */
export type SiloSheetFace = { kind: string; title: string; meta: string };

export type SiloHold = {
  /** The wall sheet that travels; null hangs a guest sheet in a bare cell of the row. A sheet that is not hung is a guest too. */
  from: SiloFacing | null;
  /** The row of the place the room comes to rest at (0 is the eye row), and stays at after `release`. */
  row: number;
  /** The sheet hangs on the way back, the row under the eye, seen by looking down. */
  below: boolean;
  /** A guest sheet's wall face. */
  face: SiloSheetFace;
  /** The back of the paper, which is the side the page is on: the theme's ground and rule, as CSS colours. */
  back: { paper: string; rule: string };
  /** Where the sheet lands: the live sheet's box. */
  rect: SiloRect;
};

export type SiloPalette = {
  /** Sheet ground and ink, as CSS colours. The room's sheets are light paper under dark ink in every theme. */
  paper: string;
  ink: string;
  muted: string;
  rule: string;
  /** The CSS font-family list for the book face on canvas text: titles, notes and the painted words. */
  font: string;
  /** The CSS font-family list for the typed hand: the kind and the meta line of a sheet. */
  mono: string;
};

export type SiloSearch = {
  /** True while the blank sheet is held at the reader and takes typing. */
  active: boolean;
  text: string;
  /** Shown on the blank sheet when it is at rest, for example "Search". */
  label: string;
  /** Shown under the typed text while results are on their way. */
  busy?: string;
};

export type SiloOptions = {
  /** The site's name, painted on the concrete in the gap above the ring. Decoration: the page's `h1` is the name. */
  name: string;
  /** The place to start settled in (a deep link, or the lobby); null starts with none (a leaf deep link). */
  place: Place | null;
  /** The way back: up to six sheets one row under the eye, seen by looking down. Each opens with `go`. */
  back: SiloRecord[];
  palette: SiloPalette;
  search: SiloSearch;
  still: boolean;
  /** 'rtl' mirrors the text on every sheet. `setDir` changes it later. */
  dir: 'ltr' | 'rtl';
  /** A weaker picture for small or slow devices: lower pixel ratio, smaller textures, no dust. */
  lite: boolean;
  /** A page to start on, held, with no flight and no arrival (a deep link). null starts in the room. */
  hold: SiloHold | null;
  /** Words painted on the wall beside the name. */
  decals: SiloDecal[];
  onGo(record: SiloRecord): void;
  /**
   * The travelling sheet changed phase. `live` is true while the page's own element is what the reader sees: at
   * `held` always, and in `arriving` only when the scene is driving that element (see `setSheetElement`). When
   * `live` is false the scene's own sheet is on screen and the page keeps its element out of sight.
   */
  onPhase(phase: SiloPhase, live: boolean): void;
  /** The pointer came to rest on a record's sheet, or left it. The page may load that record's route ahead. */
  onHover(record: SiloRecord | null): void;
  /** The reader clicked a painted word. */
  onDecal(id: SiloDecal['id']): void;
  /** The reader clicked the blank sheet. */
  onSearchRequest(): void;
  /** The reader clicked the wall: close whatever is open. While a sheet is held this is the wall beside it. */
  onDismiss(): void;
  onFirstFrame(): void;
  /** The WebGL context was lost and will not come back; show the flat page. */
  onLost(): void;
  /** The reader pulled past the end of the place (the detent) or flicked past it: the page navigates to prev, next or back[0]. */
  onLeave(to: 'prev' | 'next' | 'back'): void;
  /** The row at the eye changed (0 is the eye row of the place). The page keeps it for the history entry. */
  onRow(n: number): void;
};

export interface SiloScene {
  setSearch(search: SiloSearch): void;
  /** The name on the wall, after a change of language. */
  setName(name: string): void;
  setPalette(palette: SiloPalette): void;
  /** Redraws every sheet in the other direction. */
  setDir(dir: 'ltr' | 'rtl'): void;
  setStill(still: boolean): void;
  /** False stops every frame: tab hidden or canvas off screen. */
  setVisible(visible: boolean): void;
  /** Turn the room to a sheet, bring its row to the eye and close whatever is open (keyboard focus). */
  face(to: SiloFacing): void;
  /** The keyboard left the sheet `face` named: its ring comes off. Optional so a scene that never drew one still fits. */
  blur?(): void;
  /** Turn the room by a number of sheet columns (keyboard). Does nothing while a sheet is held at the reader. */
  turnBy(columns: number): void;
  /**
   * Bring a sheet off the wall to the reader. It lifts, turns over about its upright axis and lands covering
   * `target.rect`, while the room comes to `target.row`. Called while another
   * sheet is out, that one goes back to its place first, in the same motion. `instant` (and Still) draw the end in
   * one frame.
   */
  hold(target: SiloHold, opts?: { instant?: boolean }): void;
  /** Send the held sheet back to the wall. The room stays at the held target's level. Ends at phase `room`. */
  release(opts?: { instant?: boolean }): void;
  /**
   * The page's live sheet. From edge-on to the held pose the scene writes this element's `transform` (and its
   * `transform-origin`, `0 0`), then clears both at `held`. The element's box without a transform is the hold
   * rectangle: the scene measures it when it takes the element over, so it must be laid out (not `display: none`)
   * and have no transform of its own and no transformed or `perspective` ancestor. null means the scene's own sheet
   * carries the whole trip.
   */
  setSheetElement(el: HTMLElement | null): void;
  /**
   * The route's content is in the live sheet: the turn-over may pass edge-on. Each `hold` waits for its own call. A
   * sheet waits edge-on for 0.9 s at most, then the scene's own sheet finishes the trip (`live` false).
   */
  sheetReady(): void;
  /** The held sheet's box moved or changed size (a resize, a scroll before `release`). Not animated. */
  setHoldRect(rect: SiloRect): void;
  setDecals(decals: SiloDecal[]): void;
  resize(): void;
  dispose(): void;
  /**
   * Hang a place: its title sheet, content, way back. `dir` is `tripDir(old.rank, new.rank)`: +1 sinks the present
   * sheets and drops the new ones from above, -1 lifts the present ones out and raises the new from below, 0 redraws
   * in place. `instant` (and Still) draw the end in one frame. A sheet held at the reader goes back to the wall in
   * the same motion.
   */
  setPlace(place: Place, opts: { dir: -1 | 0 | 1; instant?: boolean }): void;
  /**
   * The place `id` is already hung: print these sheets where they hang, with no second fall. A stale `id` is ignored.
   * `head` replaces the title, line, neighbours and way back when the place now knows them.
   */
  fillPlace(id: string, sheets: PlaceSheet[], state: PlaceState, head?: Partial<Pick<Place, 'title' | 'line' | 'back' | 'prev' | 'next'>>): void;
  /** The way back, in the row under the eye: the place's parents, then the sheets held lately. Redrawn in place. */
  setBack(records: SiloRecord[]): void;
  /** Move the view by `n` rows of the place (keyboard, history). Clamped. */
  rowBy(n: number): void;
}

/** A link on the way back, or to the neighbour through height. */
export type PlaceLink = { href: string; title: string };

/**
 * One sheet of a place. `leaf` opens as a readable sheet, `place` travels to another place, `choice` is a filter or
 * sort that navigates to another state of the list (`current` marks the one in force: a ruled box round its title).
 */
export type PlaceSheet = { record: SiloRecord; target: SiloTarget; role: 'leaf' | 'place' | 'choice'; current?: boolean };

export type PlaceState = 'ready' | 'loading' | 'failed' | 'empty';

/** What the wall shows: one place at a time, published by the route's own component. See place.ts. */
export type Place = {
  /** `placeIdOf(pathname, search)`: the canonical address. */
  id: string;
  /** Printed on the title sheet, with the line under it. */
  title: string;
  line: string;
  /** Parents, nearest first, at most 3, derived from the address and never from history. */
  back: PlaceLink[];
  /** Neighbours through height: past the last row goes to `next`, below the eye row to `prev`, else `back[0]`. */
  prev?: PlaceLink;
  next?: PlaceLink;
  sheets: PlaceSheet[];
  state: PlaceState;
  rank: [section: number, depth: number];
};

export type CreateSiloScene = (canvas: HTMLCanvasElement, options: SiloOptions) => SiloScene;
