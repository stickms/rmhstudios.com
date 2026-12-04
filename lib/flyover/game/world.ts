/**
 * The run's world, built from the page (Sprint 16, feature 22, FR-2): word boxes along the path, 15's graph nodes and 05's
 * holes at the band boundaries.
 *
 * Collisions run on the flat sheet, where the bead's physics are. A word's box is measured once, in flat document px
 * (`measureWords` is called inside `ctx.measure`, whose callback runs while every posed plane's transform is cleared, V-5:
 * a `Range` inside a posed plane would otherwise return its projected box), one `Range` per word of each text node of a
 * plane, split by `Intl.Segmenter`. The world itself is plain data and knows nothing of the DOM, so it runs in node.
 *
 * The totals the score divides by are running counts: a word is counted when its row is measured, a node when it is
 * first seen. A row dropped far behind the bead keeps its place in the totals.
 */
import type { DocRect } from '../types';
import { HOLE_K } from './physics';
import type { Hole } from './physics';

export interface WordBox {
  x: number;
  y: number;
  w: number;
  h: number;
  eaten: boolean;
}
export interface WordRow {
  /** The content plane's id. */
  key: number;
  rect: DocRect;
  words: WordBox[];
  /** Bumped whenever a word of the row is eaten: the row's drawing is stale. */
  version: number;
}
export interface WorldNode {
  id: string;
  x: number;
  y: number;
  r: number;
  eaten: boolean;
}
export interface WorldHole extends Hole {
  /** The bead has crossed its row. */
  passed: boolean;
  /** ...and flew over it. */
  cleared: boolean;
}
export interface SourceNode {
  id: string;
  x: number;
  y: number;
  r: number;
}

/** The most words one row may hold (a long article paragraph is a few hundred). */
export const MAX_WORDS_PER_ROW = 400;

export interface World {
  readonly rows: ReadonlyMap<number, WordRow>;
  readonly nodes: ReadonlyMap<string, WorldNode>;
  readonly holes: readonly WorldHole[];
  hasRow(key: number): boolean;
  addRow(key: number, rect: DocRect, boxes: readonly Omit<WordBox, 'eaten'>[]): WordRow;
  dropRow(key: number): void;
  /** Eat the uneaten words the circle touches; returns how many, and marks their rows stale. */
  eatWords(x: number, y: number, r: number): number;
  /** See `list` (positions in document px); nodes outside the bead's reach are not counted. */
  seeNodes(list: readonly SourceNode[]): void;
  /** Eat the nodes the circle touches; returns them. */
  eatNodes(x: number, y: number, r: number): WorldNode[];
  addHole(x: number, y: number, r: number): WorldHole;
  hasHole(y: number): boolean;
  /** The holes as the physics sees them. */
  holeList(): readonly WorldHole[];
  noteCrossing(hole: Hole, cleared: boolean): void;
  dropHole(y: number): void;
  tally(): {
    nodesEaten: number;
    nodesSeen: number;
    wordsEaten: number;
    wordsSeen: number;
    jumps: number;
    holes: number;
  };
}

/** A circle and a box overlap. */
export function circleHitsBox(
  x: number,
  y: number,
  r: number,
  b: { x: number; y: number; w: number; h: number },
): boolean {
  const nx = Math.max(b.x, Math.min(x, b.x + b.w));
  const ny = Math.max(b.y, Math.min(y, b.y + b.h));
  const dx = x - nx;
  const dy = y - ny;
  return dx * dx + dy * dy <= r * r;
}

/**
 * @param reach the x range the bead can get to (the strip): a node outside it is not on the path and is never counted.
 */
export function createWorld(reach: { left: number; right: number }): World {
  const rows = new Map<number, WordRow>();
  const nodes = new Map<string, WorldNode>();
  const holes: WorldHole[] = [];
  let wordsSeen = 0;
  let wordsEaten = 0;
  let nodesEaten = 0;
  let holesPassed = 0;
  let jumps = 0;

  return {
    rows,
    nodes,
    holes,
    hasRow: (key) => rows.has(key),
    addRow(key, rect, boxes) {
      const old = rows.get(key);
      // A row measured again keeps what was eaten of it (same words in the same places) and is not counted twice.
      if (old) return old;
      const words: WordBox[] = [];
      for (const b of boxes) {
        if (words.length >= MAX_WORDS_PER_ROW) break;
        words.push({ x: b.x, y: b.y, w: b.w, h: b.h, eaten: false });
      }
      const row: WordRow = { key, rect: { ...rect }, words, version: 0 };
      rows.set(key, row);
      wordsSeen += words.length;
      return row;
    },
    dropRow(key) {
      rows.delete(key);
    },
    eatWords(x, y, r) {
      let n = 0;
      for (const row of rows.values()) {
        if (y + r < row.rect.y || y - r > row.rect.y + row.rect.h) continue;
        let touched = false;
        for (const w of row.words) {
          if (w.eaten || !circleHitsBox(x, y, r, w)) continue;
          w.eaten = true;
          touched = true;
          n += 1;
        }
        if (touched) row.version += 1;
      }
      wordsEaten += n;
      return n;
    },
    seeNodes(list) {
      for (const n of list) {
        if (nodes.has(n.id) || n.x < reach.left - n.r || n.x > reach.right + n.r) continue;
        nodes.set(n.id, { id: n.id, x: n.x, y: n.y, r: n.r, eaten: false });
      }
    },
    eatNodes(x, y, r) {
      const out: WorldNode[] = [];
      for (const n of nodes.values()) {
        if (n.eaten) continue;
        const reach2 = r + n.r;
        if ((n.x - x) * (n.x - x) + (n.y - y) * (n.y - y) > reach2 * reach2) continue;
        n.eaten = true;
        out.push(n);
      }
      nodesEaten += out.length;
      return out;
    },
    addHole(x, y, r) {
      const hole: WorldHole = { x, y, r, passed: false, cleared: false };
      holes.push(hole);
      return hole;
    },
    hasHole: (y) => holes.some((h) => h.y === y),
    holeList: () => holes,
    noteCrossing(hole, cleared) {
      const mine = holes.find((h) => h.x === hole.x && h.y === hole.y);
      if (!mine || mine.passed) return;
      mine.passed = true;
      holesPassed += 1;
      if (cleared) {
        mine.cleared = true;
        jumps += 1;
      }
    },
    dropHole(y) {
      const i = holes.findIndex((h) => h.y === y);
      if (i >= 0) holes.splice(i, 1);
    },
    tally: () => ({
      nodesEaten,
      nodesSeen: nodes.size,
      wordsEaten,
      wordsSeen,
      jumps,
      holes: holesPassed,
    }),
  };
}

/** A hole's radius for a bead of radius `r`. */
export function holeFor(r: number): number {
  return HOLE_K * r;
}

// ── Measuring (the DOM half; called inside `ctx.measure`) ───────────────────────────────────────────────────────────

const SKIP = 'script, style, textarea, input, select, svg, [hidden], [aria-hidden="true"]';

interface Segmenter {
  segment(input: string): Iterable<{ segment: string; index: number; isWordLike?: boolean }>;
}
type SegmenterCtor = new (locale?: string, options?: { granularity: 'word' }) => Segmenter;

/** The words of `text` as `[start, end)` index pairs. */
export function wordSpans(text: string, locale?: string): Array<[number, number]> {
  const out: Array<[number, number]> = [];
  const Ctor = (Intl as unknown as { Segmenter?: SegmenterCtor }).Segmenter;
  if (Ctor) {
    try {
      for (const s of new Ctor(locale, { granularity: 'word' }).segment(text)) {
        if (s.isWordLike) out.push([s.index, s.index + s.segment.length]);
      }
      return out;
    } catch {
      out.length = 0;
    }
  }
  const re = /\S+/g;
  for (let m = re.exec(text); m !== null; m = re.exec(text)) out.push([m.index, m.index + m[0].length]);
  return out;
}

/**
 * The boxes of every word under `root`, in flat document px. Call it only inside `ctx.measure`: the page's text is read,
 * never changed. `scroll` is the window's offset at that moment.
 */
export function measureWords(
  root: Element,
  doc: Document,
  scroll: { x: number; y: number },
  locale?: string,
): Array<Omit<WordBox, 'eaten'>> {
  const out: Array<Omit<WordBox, 'eaten'>> = [];
  const walker = doc.createTreeWalker(root, 4 /* NodeFilter.SHOW_TEXT */);
  const range = doc.createRange();
  for (let node = walker.nextNode(); node !== null && out.length < MAX_WORDS_PER_ROW; node = walker.nextNode()) {
    const text = node.nodeValue ?? '';
    if (text.trim() === '') continue;
    const parent = node.parentElement;
    if (!parent || parent.closest(SKIP) !== null) continue;
    for (const [a, b] of wordSpans(text, locale)) {
      if (out.length >= MAX_WORDS_PER_ROW) break;
      try {
        range.setStart(node, a);
        range.setEnd(node, b);
      } catch {
        continue;
      }
      const rect = range.getClientRects()[0];
      if (!rect || rect.width <= 0 || rect.height <= 0) continue;
      out.push({ x: rect.left + scroll.x, y: rect.top + scroll.y, w: rect.width, h: rect.height });
    }
  }
  range.detach();
  return out;
}
