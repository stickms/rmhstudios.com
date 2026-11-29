/**
 * Navigation (plan H2.2): ground movement, an `info_node` graph and A*.
 *
 *  - `stepMove` is the one ground-move primitive (up a step, across, down to the floor; it never
 *    walks off a ledge). Path following and link validation both use it, so a link exists exactly
 *    when an NPC can really walk it.
 *  - `NavGraph` links nodes at level start (lazily, on the first path request, so every entity has
 *    spawned) and finds paths with A*. Deterministic: ties break on node index. A request that
 *    cannot be answered returns `null` — callers fall back (hold, search, give up), never throw.
 *  - `PathFollower` walks a waypoint list.
 *
 * Environment-agnostic: no DOM.
 */
import { MASK_NPCSOLID } from '../../../tf2-game/core/constants';
import { emptyTrace } from '../../../tf2-game/core/types';
import { copy, distance, vec3, type Vec3 } from '../../../tf2-game/core/vec';
import type { SpWorld } from '../../../sp-game/world/sp-world';
import {
  NAV_LINK_RANGE,
  NAV_PROBE_ARRIVE,
  NAV_PROBE_STEP,
  NAV_PROBE_Z,
  NAV_SNAP_RANGE,
  NPC_MAX_DROP,
  NPC_PLAYER_CLEARANCE,
  NPC_STEP_HEIGHT,
  NPC_WAYPOINT_RADIUS,
} from './constants';

export interface HullBody {
  /** Entity id excluded from traces (-1 for a probe). */
  readonly id: number;
  readonly mins: Vec3;
  readonly maxs: Vec3;
  /** Link probes ignore other NPCs' boxes (they move; a node may sit under one). */
  readonly ignoreNpcs?: boolean;
}

const LIFT = 1;
const trace = emptyTrace();
const tmpUp = vec3();
const tmpAcross = vec3();
const tmpDown = vec3();

function overlapsPlayer(world: SpWorld, body: HullBody, o: Vec3): boolean {
  const p = world.player;
  if (p.dead) return false;
  const c = NPC_PLAYER_CLEARANCE;
  return (
    o.x + body.mins.x < p.origin.x + p.maxs.x + c &&
    o.x + body.maxs.x > p.origin.x + p.mins.x - c &&
    o.y + body.mins.y < p.origin.y + p.maxs.y + c &&
    o.y + body.maxs.y > p.origin.y + p.mins.y - c &&
    o.z + body.mins.z < p.origin.z + p.maxs.z &&
    o.z + body.maxs.z > p.origin.z + p.mins.z
  );
}

/**
 * Moves `origin` toward `to` (horizontally) like an NPC: up a step, across, down onto the floor.
 * Returns false (origin untouched) when blocked or when there is no floor within `NPC_MAX_DROP`.
 */
export function stepMove(
  world: SpWorld,
  body: HullBody,
  origin: Vec3,
  to: Vec3,
  avoidPlayer: boolean,
): boolean {
  const c = world.collision;
  const filter = (id: number): boolean =>
    id !== body.id &&
    !(body.ignoreNpcs && (world.entity(id) as { isNPC?(): boolean } | null)?.isNPC?.());
  // Lifted a hair: a hull resting exactly on a floor reports start-solid (node origins are on it).
  tmpDown.x = origin.x;
  tmpDown.y = origin.y;
  tmpDown.z = origin.z + LIFT;
  tmpUp.x = origin.x;
  tmpUp.y = origin.y;
  tmpUp.z = origin.z + LIFT + NPC_STEP_HEIGHT;
  c.traceHull(tmpDown, tmpUp, body.mins, body.maxs, MASK_NPCSOLID, filter, trace);
  if (trace.startSolid) return false;
  const startZ = trace.endPos.z;
  const startX = trace.endPos.x;
  const startY = trace.endPos.y;
  tmpAcross.x = to.x;
  tmpAcross.y = to.y;
  tmpAcross.z = startZ;
  tmpUp.x = startX;
  tmpUp.y = startY;
  tmpUp.z = startZ;
  c.traceHull(tmpUp, tmpAcross, body.mins, body.maxs, MASK_NPCSOLID, filter, trace);
  if (trace.startSolid || trace.fraction < 0.01) return false;
  tmpDown.x = trace.endPos.x;
  tmpDown.y = trace.endPos.y;
  tmpDown.z = trace.endPos.z;
  tmpAcross.x = tmpDown.x;
  tmpAcross.y = tmpDown.y;
  tmpAcross.z = tmpDown.z - NPC_STEP_HEIGHT - NPC_MAX_DROP;
  c.traceHull(tmpDown, tmpAcross, body.mins, body.maxs, MASK_NPCSOLID, filter, trace);
  if (trace.startSolid || trace.fraction >= 1) return false;
  if (avoidPlayer && overlapsPlayer(world, body, trace.endPos)) return false;
  copy(origin, trace.endPos);
  return true;
}

/** Drops `origin` to the floor below (up to `maxFall`); true when it landed. */
export function dropToFloor(world: SpWorld, body: HullBody, origin: Vec3, maxFall = 256): boolean {
  tmpDown.x = origin.x;
  tmpDown.y = origin.y;
  tmpDown.z = origin.z - maxFall;
  world.collision.traceHull(
    origin,
    tmpDown,
    body.mins,
    body.maxs,
    MASK_NPCSOLID,
    (id) => id !== body.id,
    trace,
  );
  if (trace.startSolid || trace.fraction >= 1) return false;
  copy(origin, trace.endPos);
  return true;
}

/** Whether a body can walk from `a` to `b` by `stepMove`s (the node link test). */
export function walkable(world: SpWorld, body: HullBody, a: Vec3, b: Vec3): boolean {
  const pos = copy(vec3(), a);
  const goal = vec3();
  for (let i = 0; i < 80; i++) {
    const dx = b.x - pos.x;
    const dy = b.y - pos.y;
    const d = Math.hypot(dx, dy);
    if (d <= NAV_PROBE_ARRIVE) return Math.abs(pos.z - b.z) <= NAV_PROBE_Z;
    const s = Math.min(NAV_PROBE_STEP, d);
    goal.x = pos.x + (dx / d) * s;
    goal.y = pos.y + (dy / d) * s;
    goal.z = pos.z;
    if (!stepMove(world, body, pos, goal, false)) return false;
  }
  return false;
}

export type WalkTest = (a: Vec3, b: Vec3) => boolean;

export interface NavNode {
  index: number;
  pos: Vec3;
  links: number[];
}

export class NavGraph {
  readonly nodes: NavNode[];

  /** `walk(a, b)` decides whether a body can go a → b; a link needs both directions. */
  constructor(
    points: readonly Vec3[],
    private readonly walk: WalkTest,
    private readonly linkRange = NAV_LINK_RANGE,
  ) {
    this.nodes = points.map((p, index) => ({ index, pos: copy(vec3(), p), links: [] }));
    for (let i = 0; i < this.nodes.length; i++)
      for (let j = i + 1; j < this.nodes.length; j++) {
        const a = this.nodes[i];
        const b = this.nodes[j];
        if (distance(a.pos, b.pos) > this.linkRange) continue;
        if (this.walk(a.pos, b.pos) && this.walk(b.pos, a.pos)) {
          a.links.push(j);
          b.links.push(i);
        }
      }
  }

  /** Nodes near `pos`, nearest first (at most `limit`). */
  nearby(pos: Vec3, limit = 4, range = NAV_SNAP_RANGE): NavNode[] {
    return this.nodes
      .map((n) => ({ n, d: distance(n.pos, pos) }))
      .filter((e) => e.d <= range)
      .sort((x, y) => x.d - y.d || x.n.index - y.n.index)
      .slice(0, limit)
      .map((e) => e.n);
  }

  /** A* over node indices; null when disconnected. */
  nodePath(start: number, goal: number): number[] | null {
    if (start === goal) return [start];
    const g = new Map<number, number>([[start, 0]]);
    const from = new Map<number, number>();
    const open = new Set<number>([start]);
    const closed = new Set<number>();
    const h = (i: number): number => distance(this.nodes[i].pos, this.nodes[goal].pos);
    while (open.size) {
      let cur = -1;
      let best = Infinity;
      for (const i of open) {
        const f = (g.get(i) ?? Infinity) + h(i);
        if (f < best - 1e-9 || (Math.abs(f - best) <= 1e-9 && i < cur)) {
          best = f;
          cur = i;
        }
      }
      if (cur === goal) {
        const out = [cur];
        while (from.has(cur)) {
          cur = from.get(cur)!;
          out.push(cur);
        }
        return out.reverse();
      }
      open.delete(cur);
      closed.add(cur);
      for (const nb of this.nodes[cur].links) {
        if (closed.has(nb)) continue;
        const ng = (g.get(cur) ?? 0) + distance(this.nodes[cur].pos, this.nodes[nb].pos);
        if (ng < (g.get(nb) ?? Infinity)) {
          g.set(nb, ng);
          from.set(nb, cur);
          open.add(nb);
        }
      }
    }
    return null;
  }

  /**
   * Waypoints from `from` to `to` (the last one is `to`), or null. Walks straight when it can,
   * else snaps both ends to nearby nodes that are really reachable and runs A* between them.
   */
  findPath(from: Vec3, to: Vec3): Vec3[] | null {
    if (distance(from, to) <= this.linkRange && this.walk(from, to)) return [copy(vec3(), to)];
    const starts = this.nearby(from).filter((n) => this.walk(from, n.pos));
    const goals = this.nearby(to).filter((n) => this.walk(n.pos, to));
    let best: number[] | null = null;
    let bestLen = Infinity;
    for (const s of starts.slice(0, 2))
      for (const e of goals.slice(0, 2)) {
        const p = this.nodePath(s.index, e.index);
        if (!p) continue;
        let len =
          distance(from, this.nodes[p[0]].pos) + distance(this.nodes[p[p.length - 1]].pos, to);
        for (let i = 1; i < p.length; i++)
          len += distance(this.nodes[p[i - 1]].pos, this.nodes[p[i]].pos);
        if (len < bestLen) {
          bestLen = len;
          best = p;
        }
      }
    if (!best) return null;
    const out = best.map((i) => copy(vec3(), this.nodes[i].pos));
    out.push(copy(vec3(), to));
    return out;
  }
}

/** The graph of a world's `info_node` entities, linked with real hull walks. */
export function buildWorldNav(world: SpWorld, body: HullBody): NavGraph {
  const points: Vec3[] = [];
  world.forEachEntity((e) => {
    if (e.classname === 'info_node') points.push(e.origin);
  });
  const probe: HullBody = { id: -1, mins: body.mins, maxs: body.maxs, ignoreNpcs: true };
  return new NavGraph(points, (a, b) => walkable(world, probe, a, b));
}

/** Walks a waypoint list. */
export class PathFollower {
  private path: Vec3[] = [];
  private i = 0;

  set(path: Vec3[] | null): void {
    this.path = path ?? [];
    this.i = 0;
  }

  clear(): void {
    this.set(null);
  }

  get active(): boolean {
    return this.i < this.path.length;
  }

  get goal(): Vec3 | null {
    return this.path.length ? this.path[this.path.length - 1] : null;
  }

  /** The waypoint to head for from `pos`, advancing past reached ones; null when finished. */
  target(pos: Vec3): Vec3 | null {
    while (this.i < this.path.length) {
      const w = this.path[this.i];
      const last = this.i === this.path.length - 1;
      const r = last ? NPC_WAYPOINT_RADIUS * 0.5 : NPC_WAYPOINT_RADIUS;
      if (Math.hypot(w.x - pos.x, w.y - pos.y) > r) return w;
      this.i++;
    }
    return null;
  }
}
