/**
 * Cover selection (plan H2.2): the `info_node`s near an NPC whose position is hidden from the
 * threat. A node is cover when a line from the standing eye height at the node to the threat's
 * eye is blocked by the map. Nearer nodes win, a farther threat is mildly preferred, and nodes
 * claimed by squadmates are skipped. Pure of entities: takes the world and the graph.
 */
import { MASK_SHOT } from '../../../tf2-game/core/constants';
import { emptyTrace } from '../../../tf2-game/core/types';
import { distance, vec3, type Vec3 } from '../../../tf2-game/core/vec';
import type { SpWorld } from '../../../sp-game/world/sp-world';
import {
  COVER_MIN_THREAT_DIST,
  COVER_SEARCH_RADIUS,
  COVER_THREAT_WEIGHT,
  NPC_EYE_HEIGHT,
} from './constants';
import type { NavGraph } from './nav';

const trace = emptyTrace();
const eye = vec3();

/** True when the map blocks the line between `a` and `b` (both are exact points). */
export function mapBlocks(world: SpWorld, a: Vec3, b: Vec3): boolean {
  world.collision.traceMap(a, b, ZERO, ZERO, MASK_SHOT, null, trace);
  return trace.fraction < 1 || trace.startSolid;
}
const ZERO = Object.freeze(vec3());

export interface CoverQuery {
  world: SpWorld;
  nav: NavGraph;
  /** The NPC's feet. */
  from: Vec3;
  /** The threat's eye. */
  threat: Vec3;
  /** Node indices another squad member already holds. */
  claimed: ReadonlySet<number>;
}

/** The node index to hide at, or -1 when there is none. */
export function pickCover(q: CoverQuery): number {
  let best = -1;
  let bestScore = Infinity;
  for (const n of q.nav.nodes) {
    if (q.claimed.has(n.index)) continue;
    const d = distance(n.pos, q.from);
    if (d > COVER_SEARCH_RADIUS) continue;
    const dt = distance(n.pos, q.threat);
    if (dt < COVER_MIN_THREAT_DIST) continue;
    eye.x = n.pos.x;
    eye.y = n.pos.y;
    eye.z = n.pos.z + NPC_EYE_HEIGHT;
    if (!mapBlocks(q.world, eye, q.threat)) continue;
    const score = d - dt * COVER_THREAT_WEIGHT;
    if (score < bestScore - 1e-9) {
      bestScore = score;
      best = n.index;
    }
  }
  return best;
}
