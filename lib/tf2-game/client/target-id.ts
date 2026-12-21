/**
 * Whose name the crosshair shows — SDK `C_TFPlayer::UpdateIDTarget` (what is under the crosshair) and
 * `CTargetID::UpdateID` (whether the player may read it): teammates always, enemies only for a Spy, a
 * Medic or a Heavy, and an enemy Spy in disguise as whoever they are disguised as.
 */

import {
  CLASS_NAMES,
  TEAM_SPECTATOR,
  TF_CLASS_HEAVYWEAPONS,
  TF_CLASS_MEDIC,
  TF_CLASS_SPY,
} from '../core/constants';
import { angleVectors, type Vec3 } from '../core/vec';
import { CLASS_DATA } from '../data/classes';
import type { NetRecord } from '../sim/net-schema';
import { TF_COND } from '../sim/conditions';
import { recordHasCond } from './hud-adapter';
import type { HudTarget } from './hud-state';

/** The view ray starts this far ahead of the eye and ends this far out (MAX_TRACE_LENGTH). */
const NEAR = 10;
const FAR = 32768;
const HALF_WIDTH = 24.5;
const STAND = 83;
const DUCK = 63;

export interface TargetPlayer {
  id: number;
  record: NetRecord;
  /** Where the player is drawn (interpolated), when known; else the record's origin. */
  origin?: Vec3;
}

export interface TargetQuery {
  eye: Vec3;
  angles: Vec3;
  localId: number;
  localTeam: number;
  localCls: number;
  players: Iterable<TargetPlayer>;
  nameOf: (id: number) => string | undefined;
  /** Whether the world stands between two points. */
  blocked: (from: Vec3, to: Vec3) => boolean;
  /** Read anyone's name whatever the class (a HUD test). */
  anyone?: boolean;
}

const num = (r: NetRecord, k: string, d = 0): number => (typeof r[k] === 'number' ? (r[k] as number) : d);

/** Distance along `dir` at which the ray enters the box, or null. */
function rayBox(from: Vec3, dir: Vec3, min: Vec3, max: Vec3): number | null {
  let near = 0;
  let far = FAR;
  for (const a of ['x', 'y', 'z'] as const) {
    if (Math.abs(dir[a]) < 1e-9) {
      if (from[a] < min[a] || from[a] > max[a]) return null;
      continue;
    }
    const t1 = (min[a] - from[a]) / dir[a];
    const t2 = (max[a] - from[a]) / dir[a];
    near = Math.max(near, Math.min(t1, t2));
    far = Math.min(far, Math.max(t1, t2));
    if (near > far) return null;
  }
  return near;
}

export function findTarget(q: TargetQuery): HudTarget | null {
  const dir = { x: 0, y: 0, z: 0 };
  angleVectors(q.angles, dir);
  const from = { x: q.eye.x + dir.x * NEAR, y: q.eye.y + dir.y * NEAR, z: q.eye.z + dir.z * NEAR };
  let best: TargetPlayer | null = null;
  let bestAt = FAR;
  for (const p of q.players) {
    const r = p.record;
    if (p.id === q.localId || num(r, 'lifeState', 1) !== 0 || num(r, 'team') < 2) continue;
    const o = p.origin ?? { x: num(r, 'ox'), y: num(r, 'oy'), z: num(r, 'oz') };
    const at = rayBox(
      from,
      dir,
      { x: o.x - HALF_WIDTH, y: o.y - HALF_WIDTH, z: o.z },
      { x: o.x + HALF_WIDTH, y: o.y + HALF_WIDTH, z: o.z + (r.ducked === true ? DUCK : STAND) },
    );
    if (at !== null && at < bestAt) {
      best = p;
      bestAt = at;
    }
  }
  if (!best) return null;
  const hit = { x: from.x + dir.x * bestAt, y: from.y + dir.y * bestAt, z: from.z + dir.z * bestAt };
  if (q.blocked(from, hit)) return null;

  const r = best.record;
  const team = num(r, 'team');
  const enemy = q.localTeam >= 2 && team !== q.localTeam;
  if (enemy && (recordHasCond(r, TF_COND.STEALTHED) || recordHasCond(r, TF_COND.STEALTHED_BLINK))) return null;
  if (enemy && recordHasCond(r, TF_COND.DISGUISED)) {
    // Read as whoever they are disguised as; nobody known is nothing shown, which gives nothing away.
    const name = q.nameOf(num(r, 'disguiseTarget'));
    const cls = num(r, 'disguiseClass');
    if (!name) return null;
    const max = CLASS_DATA[cls]?.maxHealth ?? 125;
    return { id: best.id, name, team: num(r, 'disguiseTeam'), cls, health: max, maxHealth: max, uber: null };
  }
  const reads =
    q.anyone ||
    !enemy ||
    q.localTeam === TEAM_SPECTATOR ||
    q.localCls === TF_CLASS_SPY ||
    q.localCls === TF_CLASS_MEDIC ||
    q.localCls === TF_CLASS_HEAVYWEAPONS;
  if (!reads) return null;
  const cls = num(r, 'cls');
  return {
    id: best.id,
    name: q.nameOf(best.id) ?? CLASS_NAMES[cls] ?? '',
    team,
    cls,
    health: Math.max(0, Math.round(num(r, 'health'))),
    maxHealth: Math.max(1, num(r, 'maxHealth', 1)),
    uber: null,
  };
}
