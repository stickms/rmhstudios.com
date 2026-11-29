/**
 * PVS-lite (H5.2): levels declare axis-aligned zones (rooms, the open outdoors) and the portal
 * openings between them; the compiler gives every kd leaf a cluster and writes a visibility lump
 * where a cluster sees the zones within `hops` portals of its own. Conservative about everything but
 * long sightlines through more than `hops` portals (raise `hops` or add a portal for those).
 * Pure; deterministic; no engine imports besides the lump type.
 */
import type { BspVisibility } from '../../tf2-game/formats/bsp';
import type { KdNode } from './kd';
import type { VisSource } from './types';

/** Leaf/zone overlap or containment tolerance, in units. */
const TOL = 0.5;
/** A portal must touch each of its zones within this distance. */
const PORTAL_TOUCH = 1;
/** Zone sight range when a level does not say (rooms around a room, not the whole map). */
export const DEFAULT_VIS_HOPS = 2;
/** The implicit zone for space no declared zone contains. */
export const DEFAULT_OUTSIDE_ZONE = 'outside';

export interface VisResult {
  /** Cluster per world leaf. */
  cluster: Int16Array;
  numClusters: number;
  visibility: BspVisibility;
  /** Zone names by index (declared, then the outside zone), for debugging and tests. */
  zones: string[];
  /** Zone set of each cluster. */
  clusterZones: number[][];
}

interface Box {
  min: { x: number; y: number; z: number };
  max: { x: number; y: number; z: number };
}

function zoneTable(vis: VisSource): { names: string[]; index: Map<string, number> } {
  const outside = vis.outside ?? DEFAULT_OUTSIDE_ZONE;
  const names = vis.zones.map((z) => z.name);
  if (new Set(names).size !== names.length) throw new Error('vis: duplicate zone names');
  if (names.includes(outside)) throw new Error(`vis: the implicit zone "${outside}" is declared`);
  names.push(outside);
  return { names, index: new Map(names.map((n, i) => [n, i])) };
}

const touches = (a: Box, b: Box, slack: number): boolean =>
  a.min.x <= b.max.x + slack &&
  a.max.x >= b.min.x - slack &&
  a.min.y <= b.max.y + slack &&
  a.max.y >= b.min.y - slack &&
  a.min.z <= b.max.z + slack &&
  a.max.z >= b.min.z - slack;

/** Zone-to-zone sight: `reach[z][w]` when w is within `hops` portals of z (z itself included). */
export function zoneReach(vis: VisSource): { reach: boolean[][]; names: string[] } {
  const { names, index } = zoneTable(vis);
  const n = names.length;
  const adj: number[][] = Array.from({ length: n }, () => []);
  vis.portals.forEach((p, i) => {
    const a = index.get(p.a);
    const b = index.get(p.b);
    if (a === undefined || b === undefined)
      throw new Error(`vis: portal ${i} names an unknown zone (${p.a} / ${p.b})`);
    if (a === b) throw new Error(`vis: portal ${i} joins zone ${p.a} to itself`);
    for (const [z, nm] of [
      [a, p.a],
      [b, p.b],
    ] as const) {
      if (z < vis.zones.length && !touches(p, vis.zones[z], PORTAL_TOUCH))
        throw new Error(`vis: portal ${i} does not touch zone ${nm}`);
    }
    adj[a].push(b);
    adj[b].push(a);
  });
  const hops = vis.hops ?? DEFAULT_VIS_HOPS;
  const reach: boolean[][] = [];
  for (let s = 0; s < n; s++) {
    const seen = new Array<boolean>(n).fill(false);
    seen[s] = true;
    let frontier = [s];
    for (let h = 0; h < hops && frontier.length; h++) {
      const next: number[] = [];
      for (const u of frontier)
        for (const v of adj[u])
          if (!seen[v]) {
            seen[v] = true;
            next.push(v);
          }
      frontier = next;
    }
    reach.push(seen);
  }
  return { reach, names };
}

/** Source's visibility RLE: runs of zero bytes become `0, count`. */
function compressRow(row: Uint8Array, out: number[]): void {
  for (let i = 0; i < row.length; i++) {
    if (row[i] !== 0) {
      out.push(row[i]);
      continue;
    }
    let run = 1;
    while (i + run < row.length && row[i + run] === 0 && run < 255) run++;
    out.push(0, run);
    i += run - 1;
  }
}

/**
 * @param leafBoxes min xyz then max xyz per leaf, for the first `worldLeaves` leaves (the world model).
 */
export function buildVisibility(
  vis: VisSource,
  leafBoxes: ArrayLike<number>,
  worldLeaves: number,
): VisResult {
  const { reach, names } = zoneReach(vis);
  const outside = names.length - 1;
  const zones = vis.zones;
  for (const z of zones) {
    if (!(z.max.x > z.min.x && z.max.y > z.min.y && z.max.z > z.min.z))
      throw new Error(`vis: zone ${z.name} has no volume`);
  }

  const setKey = new Map<string, number>();
  const clusterZones: number[][] = [];
  const cluster = new Int16Array(worldLeaves);
  for (let l = 0; l < worldLeaves; l++) {
    const o = l * 6;
    const lo = [leafBoxes[o], leafBoxes[o + 1], leafBoxes[o + 2]];
    const hi = [leafBoxes[o + 3], leafBoxes[o + 4], leafBoxes[o + 5]];
    let set: number[] | null = null;
    for (let z = 0; z < zones.length && !set; z++) {
      const a = zones[z];
      if (
        lo[0] >= a.min.x - TOL &&
        lo[1] >= a.min.y - TOL &&
        lo[2] >= a.min.z - TOL &&
        hi[0] <= a.max.x + TOL &&
        hi[1] <= a.max.y + TOL &&
        hi[2] <= a.max.z + TOL
      )
        set = [z]; // first declared containing zone wins: list small rooms before the big outdoors
    }
    if (!set) {
      set = [];
      for (let z = 0; z < zones.length; z++) {
        const a = zones[z];
        if (
          hi[0] - TOL > a.min.x &&
          lo[0] + TOL < a.max.x &&
          hi[1] - TOL > a.min.y &&
          lo[1] + TOL < a.max.y &&
          hi[2] - TOL > a.min.z &&
          lo[2] + TOL < a.max.z
        )
          set.push(z);
      }
      set.push(outside); // it also extends past every declared zone
    }
    const key = set.join(',');
    let c = setKey.get(key);
    if (c === undefined) {
      c = clusterZones.length;
      if (c > 0x7fff) throw new Error('vis: too many clusters');
      setKey.set(key, c);
      clusterZones.push(set);
    }
    cluster[l] = c;
  }
  if (clusterZones.length === 0) clusterZones.push([outside]);

  const n = clusterZones.length;
  const rowBytes = (n + 7) >> 3;
  const rows: Uint8Array[] = [];
  for (let c = 0; c < n; c++) {
    const seen = new Array<boolean>(names.length).fill(false);
    for (const z of clusterZones[c])
      for (let w = 0; w < names.length; w++) if (reach[z][w]) seen[w] = true;
    const row = new Uint8Array(rowBytes);
    for (let d = 0; d < n; d++) {
      if (clusterZones[d].some((w) => seen[w])) row[d >> 3] |= 1 << (d & 7);
    }
    rows.push(row);
  }
  const body: number[] = [];
  const offsets = new Int32Array(n * 2);
  const header = 4 + n * 8;
  for (let c = 0; c < n; c++) {
    offsets[c * 2] = header + body.length;
    compressRow(rows[c], body);
    offsets[c * 2 + 1] = header + body.length; // PAS: the same row (areas are not used)
    compressRow(rows[c], body);
  }
  const data = new Uint8Array(header + body.length);
  const view = new DataView(data.buffer);
  view.setInt32(0, n, true);
  for (let i = 0; i < n * 2; i++) view.setInt32(4 + i * 4, offsets[i], true);
  data.set(body, header);
  return {
    cluster,
    numClusters: n,
    visibility: { numClusters: n, bitOfs: offsets, data },
    zones: names,
    clusterZones,
  };
}

/** An axial plane a kd leaf must not straddle. */
export interface ZonePlane {
  axis: 0 | 1 | 2;
  dist: number;
}

/** The six bounding planes of every zone, deduplicated and sorted (deterministic). */
export function zonePlanes(vis: VisSource): ZonePlane[] {
  const seen = new Set<string>();
  const out: ZonePlane[] = [];
  for (const z of vis.zones) {
    const lo = [z.min.x, z.min.y, z.min.z];
    const hi = [z.max.x, z.max.y, z.max.z];
    for (let axis = 0; axis < 3; axis++) {
      for (const dist of [lo[axis], hi[axis]]) {
        const k = `${axis}:${dist}`;
        if (seen.has(k)) continue;
        seen.add(k);
        out.push({ axis: axis as 0 | 1 | 2, dist });
      }
    }
  }
  return out.sort((a, b) => a.axis - b.axis || a.dist - b.dist);
}

/**
 * Splits every kd leaf that a zone plane cuts through, so each leaf lies wholly inside or outside
 * each zone (a cluster then names a zone exactly). Brush lists follow the kd rule: a brush joins each
 * side it overlaps with positive thickness. Collision is unchanged (more, smaller leaves).
 */
export function splitTreeAtPlanes(
  node: KdNode,
  planes: ZonePlane[],
  bmin: ArrayLike<number>,
  bmax: ArrayLike<number>,
): KdNode {
  if (!node.leaf) {
    return {
      ...node,
      front: splitTreeAtPlanes(node.front, planes, bmin, bmax),
      back: splitTreeAtPlanes(node.back, planes, bmin, bmax),
    };
  }
  for (const p of planes) {
    if (!(p.dist > node.mins[p.axis] + TOL && p.dist < node.maxs[p.axis] - TOL)) continue;
    const frontItems = node.items.filter((id) => bmax[id * 3 + p.axis] > p.dist);
    const backItems = node.items.filter((id) => bmin[id * 3 + p.axis] < p.dist);
    const frontMins: [number, number, number] = [...node.mins];
    frontMins[p.axis] = p.dist;
    const backMaxs: [number, number, number] = [...node.maxs];
    backMaxs[p.axis] = p.dist;
    const front: KdNode = { leaf: true, items: frontItems, mins: frontMins, maxs: node.maxs };
    const back: KdNode = { leaf: true, items: backItems, mins: node.mins, maxs: backMaxs };
    return {
      leaf: false,
      axis: p.axis,
      dist: p.dist,
      mins: node.mins,
      maxs: node.maxs,
      front: splitTreeAtPlanes(front, planes, bmin, bmax),
      back: splitTreeAtPlanes(back, planes, bmin, bmax),
    };
  }
  return node;
}
