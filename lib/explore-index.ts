/**
 * Explore's index (the page's landing view with no query): every kind of place on the site as a hub, and the things in
 * it as leaves, drawn as one node graph on the edition's navy panel. This module is the model and the layout, pure and
 * free of React, so the server lays the graph out once and the page only places links where it says. The web is drawn
 * twice from it: as SVG in the markup (`components/explore/ExploreIndex.tsx`), which is the web without script, and on
 * a canvas over it (`components/explore/web/`) once that has loaded.
 *
 * Positions are in a fixed coordinate space, 1000 wide by `WIDE_H` (from 720px) or `TALL_H` (phone) tall. The links,
 * the SVG and the canvas all fit that space into the map's box with one scale on both axes, centred (the links' `--k`,
 * the SVG's `xMidYMid meet`, the canvas's `projection`), so a link and the end of its line always meet and a cluster
 * stays round on a box of any shape. The layout is deterministic: the same input draws the same graph on the server and
 * in every browser.
 */

export const HUB_IDS = ['games', 'apps', 'people', 'communities', 'tags', 'library', 'writing', 'posts'] as const;
export type HubId = (typeof HUB_IDS)[number];

/**
 * The wide space is square: from 1152px the map is as tall as it is wide (the hero's row is never shorter than the
 * map's width), and at 1024px a little taller (411 x 478), so a square space fills it with no band at the sides and a
 * thin one above and below. From 720px to 1023px the map takes this shape outright.
 */
export const WIDE_H = 1000;
export const TALL_H = 1500;

/**
 * How close Explore's sections come to their hub: the cluster fills the window at three times the hero's scale, centred
 * on the hub's wide seat. The sections' canvas flies there (`components/explore/web/draw.ts`, `sectionCamera`), and
 * each section's still drawing (`ExploreSections`) shows the same view.
 */
export const SECTION_ZOOM = 3;

export interface IndexLeafInput {
  key: string;
  title: string;
  href: string;
  /** A square picture (a game's art, an avatar). Absent draws a dot. */
  image?: string | null;
  /** Round picture (people). */
  round?: boolean;
}

export interface IndexHubInput {
  id: HubId;
  href: string;
  leaves: IndexLeafInput[];
  /** The hub's real size where it is known and larger than the leaves loaded. Absent: the leaves are all of it. */
  total?: number;
}

export interface Point {
  x: number;
  y: number;
}

export interface IndexLeaf extends IndexLeafInput {
  wide: Point;
  tall: Point;
}

export interface IndexHub {
  id: HubId;
  href: string;
  /** How many things the hub holds (its leaves). */
  count: number;
  /** The hub's real size (a catalog's length, a head count), for its label; `count` when only the leaves are known. */
  total: number;
  wide: Point;
  tall: Point;
  leaves: IndexLeaf[];
}

export type ExploreStatId = 'people' | 'posts' | 'games';

export interface ExploreStat {
  id: ExploreStatId;
  value: number;
}

/** The stat cards, in reading order, keeping only the numbers that are known and above zero (no invented figures). */
export function exploreStats(values: Partial<Record<ExploreStatId, number | null>>): ExploreStat[] {
  return (['people', 'posts', 'games'] as const).flatMap((id): ExploreStat[] => {
    const value = values[id];
    return typeof value === 'number' && Number.isFinite(value) && value > 0 ? [{ id, value }] : [];
  });
}

export interface ExploreIndexModel {
  hubs: IndexHub[];
  stats: ExploreStat[];
  /** Faint hub-to-hub ties, as index pairs into `hubs`. */
  ties: Array<[number, number]>;
}

/** The most leaves a hub draws: enough to read as a cluster, few enough to stay a drawing. */
export const MAX_LEAVES = 18;

// Hand-placed hub seats, as fractions of the space, in `HUB_IDS` order. The wide seats scatter like a constellation,
// the three clusters of pictures (games, apps, people) on staggered rows so their thumbnails do not crowd one band;
// the tall ones zigzag down the phone.
const WIDE_SEATS: Record<HubId, Point> = {
  games: { x: 0.47, y: 0.3 },
  apps: { x: 0.82, y: 0.17 },
  people: { x: 0.16, y: 0.19 },
  communities: { x: 0.7, y: 0.55 },
  tags: { x: 0.27, y: 0.6 },
  library: { x: 0.86, y: 0.8 },
  writing: { x: 0.55, y: 0.84 },
  posts: { x: 0.15, y: 0.86 },
};
const TALL_SEATS: Record<HubId, Point> = {
  games: { x: 0.32, y: 0.1 },
  apps: { x: 0.7, y: 0.22 },
  people: { x: 0.28, y: 0.35 },
  communities: { x: 0.7, y: 0.43 },
  tags: { x: 0.3, y: 0.55 },
  library: { x: 0.7, y: 0.67 },
  writing: { x: 0.3, y: 0.8 },
  posts: { x: 0.68, y: 0.92 },
};

const TIES: Array<[HubId, HubId]> = [
  ['games', 'apps'],
  ['games', 'people'],
  ['people', 'tags'],
  ['communities', 'tags'],
  ['communities', 'library'],
  ['communities', 'games'],
  ['writing', 'library'],
  ['writing', 'posts'],
  ['posts', 'tags'],
];

/** FNV-1a: a stable 32-bit hash of the leaf's key, the layout's only source of variety. */
export function hash(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

const GOLDEN = Math.PI * (3 - Math.sqrt(5));
const round1 = (n: number) => Math.round(n * 10) / 10;

/**
 * Seat a hub's leaves around it on a loose spiral: each leaf turns by the golden angle from the last and steps out a
 * little, with a per-leaf wobble from its key, so a cluster reads as grown rather than drawn with a compass. Points stay
 * inside the space with a margin.
 */
function spread(
  centre: Point,
  keys: string[],
  w: number,
  h: number,
  base: number,
  step: number,
  margin: number,
): Point[] {
  const turn = (hash(keys.join('|')) % 360) * (Math.PI / 180);
  return keys.map((key, i) => {
    const wobble = (hash(key) % 1000) / 1000;
    const r = base + step * Math.sqrt(i + 1) + wobble * step * 0.8;
    const a = turn + i * GOLDEN + (wobble - 0.5) * 0.5;
    const x = Math.min(w - margin, Math.max(margin, centre.x + Math.cos(a) * r));
    const y = Math.min(h - margin, Math.max(margin, centre.y + Math.sin(a) * r * 0.9));
    return { x, y };
  });
}

/** A box no leaf may sit in: a hub's name. */
interface Box {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
}

/**
 * Push apart nodes that sit closer than `gap` (and leaves off every hub), a fixed number of rounds, in a fixed order, so
 * no node covers another one's target, and push leaves up or down out of every hub's name (`boxes`), the shorter way.
 * Hubs stay put; leaves move.
 */
function relax(
  hubs: Point[],
  leaves: Point[],
  boxes: Box[],
  gap: number,
  w: number,
  h: number,
  margin: number,
): void {
  for (let round = 0; round < 40; round++) {
    let moved = false;
    for (let i = 0; i < leaves.length; i++) {
      const a = leaves[i]!;
      const others: Point[] = [...hubs, ...leaves.slice(0, i), ...leaves.slice(i + 1)];
      for (const b of others) {
        const dx = a.x - b.x;
        const dy = a.y - b.y;
        const d = Math.hypot(dx, dy);
        if (d >= gap) continue;
        // Coincident points part along a fixed direction from the index, so the result never depends on chance.
        const ux = d > 0.01 ? dx / d : Math.cos(i);
        const uy = d > 0.01 ? dy / d : Math.sin(i);
        const push = (gap - d) / (hubs.includes(b) ? 1 : 2);
        a.x = Math.min(w - margin, Math.max(margin, a.x + ux * push));
        a.y = Math.min(h - margin, Math.max(margin, a.y + uy * push));
        moved = true;
      }
      for (const b of boxes) {
        if (a.x <= b.x0 || a.x >= b.x1 || a.y <= b.y0 || a.y >= b.y1) continue;
        const up = a.y - b.y0 < b.y1 - a.y;
        a.y = up ? b.y0 : b.y1;
        if (a.y < margin || a.y > h - margin) a.y = up ? b.y1 : b.y0;
        moved = true;
      }
    }
    if (!moved) break;
  }
  for (const p of leaves) {
    p.x = round1(p.x);
    p.y = round1(p.y);
  }
}

/** Keep a node's picture (13 units of half-width on the wide map, about 30 on the phone's) off the map's edge. */
export const WIDE_MARGIN = 32;
export const TALL_MARGIN = 56;

/** The hubs' names in English, in characters, to size the box each name covers (`nameBox`). */
const NAME_CHARS: Record<HubId, number> = {
  games: 5,
  apps: 4,
  people: 6,
  communities: 11,
  tags: 8,
  library: 7,
  writing: 7,
  posts: 5,
};

/**
 * The box a hub's name covers (`.xi-hub__label`: 12px mono beside the hub, from 12px above its centre to 4px below, its
 * count after it), grown by half a leaf's picture (10px) so no picture's centre comes near it, in the layout's units
 * at a small map of that layout (`px`: CSS pixels per unit; 0.45 at 1024px, 0.34 on a 390px phone), where the name is
 * largest in units. It is on the hub's right, or its left where the stylesheet flips it (`data-flip-wide`,
 * `data-flip-tall`). Other languages' names differ in length; English sets the size.
 */
function nameBox(hub: Point, id: HubId, total: number, px: number, flip: boolean): Box {
  const width = 7.2 * NAME_CHARS[id] + 5 * String(total).length + 10;
  const near = (6 - 10) / px;
  const far = (6 + width + 10) / px;
  return {
    x0: flip ? hub.x - far : hub.x + near,
    x1: flip ? hub.x - near : hub.x + far,
    y0: hub.y - 22 / px,
    y1: hub.y + 14 / px,
  };
}

export function layoutExploreIndex(input: IndexHubInput[]): ExploreIndexModel {
  const hubs: IndexHub[] = input
    .filter((hub) => hub.leaves.length > 0)
    .map((hub) => {
      const leaves = hub.leaves.slice(0, MAX_LEAVES);
      const keys = leaves.map((l) => `${hub.id}:${l.key}`);
      const wideSeat = { x: WIDE_SEATS[hub.id].x * 1000, y: WIDE_SEATS[hub.id].y * WIDE_H };
      const tallSeat = { x: TALL_SEATS[hub.id].x * 1000, y: TALL_SEATS[hub.id].y * TALL_H };
      const wide = spread(wideSeat, keys, 1000, WIDE_H, 40, 30, WIDE_MARGIN);
      const tall = spread(tallSeat, keys, 1000, TALL_H, 70, 60, TALL_MARGIN);
      return {
        id: hub.id,
        href: hub.href,
        count: hub.leaves.length,
        total: Math.max(hub.total ?? 0, hub.leaves.length),
        wide: { x: round1(wideSeat.x), y: round1(wideSeat.y) },
        tall: { x: round1(tallSeat.x), y: round1(tallSeat.y) },
        leaves: leaves.map((leaf, i) => ({ ...leaf, wide: wide[i]!, tall: tall[i]! })),
      };
    });
  // Space the leaves out across the whole map, in each layout: about 34 units apart on the wide map (a 26px picture with
  // room to aim at), and the same share of the phone's narrower width on the tall one.
  relax(
    hubs.map((h) => h.wide),
    hubs.flatMap((h) => h.leaves.map((l) => l.wide)),
    hubs.map((h) => nameBox(h.wide, h.id, h.total, 0.45, h.wide.x > 800)),
    50,
    1000,
    WIDE_H,
    WIDE_MARGIN,
  );
  relax(
    hubs.map((h) => h.tall),
    hubs.flatMap((h) => h.leaves.map((l) => l.tall)),
    hubs.map((h) => nameBox(h.tall, h.id, h.total, 0.34, h.tall.x > 600)),
    92,
    1000,
    TALL_H,
    TALL_MARGIN,
  );
  const at = new Map(hubs.map((hub, i) => [hub.id, i]));
  const ties = TIES.flatMap(([a, b]): Array<[number, number]> => {
    const i = at.get(a);
    const j = at.get(b);
    return i === undefined || j === undefined ? [] : [[i, j]];
  });
  return { hubs, stats: [], ties };
}

/** One SVG path drawing a hub's spokes in one layout. */
export function spokePath(hub: IndexHub, layout: 'wide' | 'tall'): string {
  const c = hub[layout];
  return hub.leaves.map((leaf) => `M${c.x} ${c.y}L${leaf[layout].x} ${leaf[layout].y}`).join('');
}

/**
 * How many dust spokes a hub throws, and how far, in each layout's units (the tall map is narrow on screen). Tuned to
 * the edition's capture at 1440 x 900: its starbursts are sparse, about 10 to 20 spokes a hub, and reach a fifth of
 * the panel's width, so a dozen dust spokes from a little past the hub's square out to past its leaves, rather than a
 * dense, short burst.
 */
export const DUST = { count: 14, wide: [40, 165], tall: [70, 210] } as const;

/**
 * A hub's dust: fine spokes to small dots around it, like the starbursts on shopify.com/editions' index. Decoration
 * only (no link, no label), deterministic from the hub's id, so the server and every browser draw the same burst. The
 * points are the dots; each has a spoke from the hub.
 */
export function dustPoints(hub: IndexHub, layout: 'wide' | 'tall'): Point[] {
  const c = hub[layout];
  const [near, far] = DUST[layout];
  const h = layout === 'wide' ? WIDE_H : TALL_H;
  return Array.from({ length: DUST.count }, (_, i) => {
    const a = (hash(`${hub.id}:${layout}:a:${i}`) % 3600) / 3600 * Math.PI * 2;
    const r = near + ((hash(`${hub.id}:${layout}:r:${i}`) % 1000) / 1000) ** 0.7 * (far - near);
    return {
      x: Math.round(Math.min(996, Math.max(4, c.x + Math.cos(a) * r))),
      y: Math.round(Math.min(h - 4, Math.max(4, c.y + Math.sin(a) * r))),
    };
  });
}

/** `dustPoints` as SVG paths: `lines` is the spokes; `dots` is a zero-length segment per dot, drawn as a round cap. */
export function dustPath(hub: IndexHub, layout: 'wide' | 'tall'): { lines: string; dots: string } {
  const c = hub[layout];
  let lines = '';
  let dots = '';
  for (const { x, y } of dustPoints(hub, layout)) {
    lines += `M${c.x} ${c.y}L${x} ${y}`;
    dots += `M${x} ${y}h0`;
  }
  return { lines, dots };
}

/** The ties between hubs in one layout. */
export function tiePath(model: ExploreIndexModel, layout: 'wide' | 'tall'): string {
  return model.ties
    .map(([i, j]) => {
      const a = model.hubs[i]![layout];
      const b = model.hubs[j]![layout];
      return `M${a.x} ${a.y}L${b.x} ${b.y}`;
    })
    .join('');
}
