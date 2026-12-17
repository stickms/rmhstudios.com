/**
 * The silo: the contract between the scene (silo-scene.ts, three.js, loaded lazily) and the page
 * around it (SiloHome.tsx). This file imports nothing, so either side can read it without pulling
 * the other in.
 *
 * The page owns words, data, routing and the search text. The scene owns the picture, the camera
 * and the pointer. Text reaches the scene already translated.
 */

/** One action drawn at the head of the reading sheet, for example "Read here". */
export type SiloAction = { id: string; label: string };

/** One block of the reading sheet. `list` is drawn in two columns under the text. */
export type SiloBlock = { heading: string; text?: string; list?: string[] };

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
  /** `read` brings the sheet to the reader. `go` reports `onGo` and leaves the page. */
  open: 'read' | 'go';
  /** Reading content, when it is already known. The page may send it later with `setBody`. */
  body?: SiloBlock[];
  actions?: SiloAction[];
};

export type SiloSection = {
  /** 'search' | 'fields' | 'register' | 'rindex' | 'reader' | 'library', in that order. */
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

/** A sheet for the room to turn to without opening it. `below` is the row under the ring, seen by looking down. */
export type SiloFacing = { kind: 'section'; index: number } | { kind: 'record'; id: string } | { kind: 'below'; id: string };

export type SiloPalette = {
  /** Sheet ground and ink, as CSS colours. The room's sheets are light paper under dark ink in every theme. */
  paper: string;
  ink: string;
  muted: string;
  rule: string;
  /** The CSS font-family list for canvas text. */
  font: string;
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
  /** Six sheets one row under the ring, seen by looking down. Each opens with `go`. */
  below: SiloRecord[];
  palette: SiloPalette;
  search: SiloSearch;
  still: boolean;
  /** 'rtl' mirrors the text on every sheet. `setDir` changes it later. */
  dir: 'ltr' | 'rtl';
  /** A weaker picture for small or slow devices: lower pixel ratio, smaller textures, no dust. */
  lite: boolean;
  /** The sheet the reader opened, or null when it went back to the wall. */
  onRead(record: SiloRecord | null): void;
  onGo(record: SiloRecord): void;
  onAction(record: SiloRecord, actionId: string): void;
  /** 0 is the ring at eye level; 1 to 6 are the sections above it. */
  onLevel(level: number): void;
  /** The reader clicked the blank sheet. */
  onSearchRequest(): void;
  /** The reader clicked the wall: close whatever is open. */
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
  /** Send reading content for a record once it has loaded; redraws the sheet if it is open. Without `actions` the ones already sent stay. */
  setBody(recordId: string, body: SiloBlock[], actions?: SiloAction[]): void;
  /** A record's actions on their own: the ones known before its content loads, or a label that changed. */
  setActions(recordId: string, actions: SiloAction[]): void;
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
  read(recordId: string): void;
  unread(): void;
  /** Scroll the open reading sheet by a fraction of its visible height (keyboard). */
  scrollRead(pages: number): void;
  resize(): void;
  dispose(): void;
}

export type CreateSiloScene = (canvas: HTMLCanvasElement, options: SiloOptions) => SiloScene;
