/**
 * The web's points as one table, by node index: every hub, then every hub's leaves, then every hub's dust, with the
 * per-hub ranges and the faint cross lines that tie them together. The model's own seats make the home table; the
 * simulation (`./sim`) keeps a second, live table with the same index tables and its own coordinates, and `drawWeb`
 * draws either one. Pure: no DOM.
 */
import { dustPoints, hash, type ExploreIndexModel, type IndexHub } from '@/lib/explore-index';

export type Layout = 'wide' | 'tall';

export interface WebNodes {
  /** Hubs, leaves and dust together. */
  count: number;
  /** The hub count: node `i < hubs` is `model.hubs[i]`. */
  hubs: number;
  /** Positions in model units, by node index. */
  x: Float64Array;
  y: Float64Array;
  /** Per hub: the node index of its first leaf, and how many leaves it has. */
  leafStart: number[];
  leafCount: number[];
  /** Per hub: the node index of its first dust dot, and how many dots it has. */
  dustStart: number[];
  dustCount: number[];
  /** Per node: its hub's node index; -1 for a hub. */
  parent: Int32Array;
  /** The faint lines from a leaf to a hub that is not its own, as `[leaf node, hub node]`. */
  cross: Array<[number, number]>;
}

const homes = new WeakMap<ExploreIndexModel, Partial<Record<Layout, WebNodes>>>();

/** The nearest hub to a point other than `own`, by index, or -1 when there is none. */
function nearestOther(model: ExploreIndexModel, layout: Layout, own: IndexHub, x: number, y: number): number {
  let best = -1;
  let d = Infinity;
  model.hubs.forEach((other, i) => {
    if (other === own) return;
    const e = Math.hypot(other[layout].x - x, other[layout].y - y);
    if (e < d) {
      d = e;
      best = i;
    }
  });
  return best;
}

/**
 * The model's own seats in one layout, as a node table. Cached per model and layout and shared, so nobody may write
 * to it. The edition's web is crossed by faint lines from a node to a hub that is not its own: one leaf in three
 * (fixed by its key) throws one to the hub nearest it at home.
 */
export function homeNodes(model: ExploreIndexModel, layout: Layout): WebNodes {
  const byLayout = homes.get(model) ?? {};
  homes.set(model, byLayout);
  return (byLayout[layout] ??= build(model, layout));
}

function build(model: ExploreIndexModel, layout: Layout): WebNodes {
  const H = model.hubs.length;
  const dust = model.hubs.map((hub) => dustPoints(hub, layout));
  const leaves = model.hubs.reduce((n, hub) => n + hub.leaves.length, 0);
  const count = H + leaves + dust.reduce((n, d) => n + d.length, 0);
  const x = new Float64Array(count);
  const y = new Float64Array(count);
  const parent = new Int32Array(count).fill(-1);
  const leafStart: number[] = [];
  const leafCount: number[] = [];
  const dustStart: number[] = [];
  const dustCount: number[] = [];
  const cross: Array<[number, number]> = [];

  model.hubs.forEach((hub, i) => {
    x[i] = hub[layout].x;
    y[i] = hub[layout].y;
  });
  let n = H;
  model.hubs.forEach((hub, i) => {
    leafStart.push(n);
    leafCount.push(hub.leaves.length);
    for (const leaf of hub.leaves) {
      x[n] = leaf[layout].x;
      y[n] = leaf[layout].y;
      parent[n] = i;
      if (hash(`${hub.id}:${leaf.key}:cross`) % 3 === 0) {
        const other = nearestOther(model, layout, hub, leaf[layout].x, leaf[layout].y);
        if (other >= 0) cross.push([n, other]);
      }
      n++;
    }
  });
  model.hubs.forEach((_, i) => {
    dustStart.push(n);
    dustCount.push(dust[i]!.length);
    for (const p of dust[i]!) {
      x[n] = p.x;
      y[n] = p.y;
      parent[n] = i;
      n++;
    }
  });
  return { count, hubs: H, x, y, leafStart, leafCount, dustStart, dustCount, parent, cross };
}
