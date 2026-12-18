/**
 * The silo: the contract between the scene (silo-scene.ts, three.js, loaded lazily) and the page
 * around it (Room.tsx). This file imports nothing, so either side can read it without pulling
 * the other in.
 *
 * The page owns words, data, routing and the search text. The scene owns the picture, the camera
 * and the pointer. Text reaches the scene already translated.
 */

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
};

export type SiloSection = {
  /** 'search' | 'fields' | 'register' | 'reports' | 'reader' | 'library', in that order. */
  id: string;
  /** Drawn on the section sheet in the ring at eye level. */
  name: string;
  /** One line under the name. */
  line: string;
  /** At most twelve are shown, stacked above the ring in a checkerboard. */
  records: SiloRecord[];
};

/** What a ring sheet says: the section's name and the line under it. */
export type SiloLabel = { name: string; line: string };

/** A word painted on the concrete beside the site's name. A click reports `onDecal`. Four at most. */
export type SiloDecal = { id: 'light' | 'motion' | 'account' | 'studio'; text: string };

/**
 * A sheet for the room to turn to without opening it. `below` is the row under the ring (the sheets held lately),
 * seen by looking down.
 * `decal` is a painted word, at the ring's level.
 */
export type SiloFacing =
  | { kind: 'section'; index: number }
  | { kind: 'record'; id: string }
  | { kind: 'below'; id: string }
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
  /** The wall sheet that travels; null hangs a guest sheet in the section's stack. A sheet that is not hung is a guest too. */
  from: SiloFacing | null;
  /** The section the room turns to. null is the row under the ring, seen by looking down. */
  sectionIndex: number | null;
  /** The level the room comes to rest at, and stays at after `release`. */
  level: number;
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
  sections: SiloSection[];
  /** Up to six sheets one row under the ring, seen by looking down: the sheets held lately. Each opens with `go`. */
  below: SiloRecord[];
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
  /** 0 is the ring at eye level; 1 to 6 are the sections above it. */
  onLevel(level: number): void;
  /** The reader clicked the blank sheet. */
  onSearchRequest(): void;
  /** The reader clicked the wall: close whatever is open. While a sheet is held this is the wall beside it. */
  onDismiss(): void;
  onFirstFrame(): void;
  /** The WebGL context was lost and will not come back; show the flat page. */
  onLost(): void;
};

export interface SiloScene {
  /**
   * Replace one section's records. With `fall` they drop in from above again; without it a sheet that is already
   * hung is redrawn where it is. A slot left without a record gives up its drawing.
   */
  setRecords(sectionIndex: number, records: SiloRecord[], fall?: boolean): void;
  setBelow(records: SiloRecord[]): void;
  /** The six ring sheets' words, in section order: a change of language, or a catalog that arrived late. */
  setLabels(labels: SiloLabel[]): void;
  setSearch(search: SiloSearch): void;
  /** The name on the wall, after a change of language. */
  setName(name: string): void;
  setPalette(palette: SiloPalette): void;
  /** Redraws every sheet in the other direction. */
  setDir(dir: 'ltr' | 'rtl'): void;
  setStill(still: boolean): void;
  /** False stops every frame: tab hidden or canvas off screen. */
  setVisible(visible: boolean): void;
  setLevel(level: number): void;
  /** Turn the room to a sheet, bring its level to the eye and close whatever is open (keyboard focus). */
  face(to: SiloFacing): void;
  /** Turn the room by a number of sheet columns (keyboard). Does nothing while a sheet is held at the reader. */
  turnBy(columns: number): void;
  /**
   * Bring a sheet off the wall to the reader. It lifts, turns over about its upright axis and lands covering
   * `target.rect`, while the room turns to `target.sectionIndex` and comes to `target.level`. Called while another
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
}

export type CreateSiloScene = (canvas: HTMLCanvasElement, options: SiloOptions) => SiloScene;
