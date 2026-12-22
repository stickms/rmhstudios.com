/**
 * Whose name the crosshair shows — SDK `C_TFPlayer::UpdateIDTarget` (what is under the crosshair) and
 * `CTargetID::IsValidIDTarget` (whether the player may read it): teammates and the team's buildings, anyone
 * for a Spy or a spectator, and an enemy Spy disguised as one of the team as whoever he pretends to be.
 */

import { CLASS_NAMES, TEAM_SPECTATOR, TF_CLASS_MEDIC, TF_CLASS_SPY } from '../core/constants';
import { angleVectors, type Vec3 } from '../core/vec';
import { DISPENSER, SENTRY, TELEPORTER } from '../data/buildings';
import { CLASS_DATA } from '../data/classes';
import type { NetRecord } from '../sim/net-schema';
import { TF_COND } from '../sim/conditions';
import { recordHasCond } from './hud-adapter';
import { maxBuffedHealth, type HudBuildingKind, type HudTarget } from './hud-state';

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

/** A building in the world (`type` is its net type). */
export interface TargetBuilding extends TargetPlayer {
  type: string;
}

const BOXES: Readonly<Record<string, { mins: Vec3; maxs: Vec3 }>> = {
  sentrygun: SENTRY,
  dispenser: DISPENSER,
  teleporter: TELEPORTER,
};

/** What the local player looks like: his own team, unless he wears an enemy disguise. */
const looksLike = (team: number, r: NetRecord | null | undefined): number =>
  r && recordHasCond(r, TF_COND.DISGUISED) ? num(r, 'disguiseTeam') : team;

export interface TargetQuery {
  eye: Vec3;
  angles: Vec3;
  localId: number;
  localTeam: number;
  localCls: number;
  /** The local player's record: his disguise decides who he looks like. */
  local?: NetRecord | null;
  players: Iterable<TargetPlayer>;
  buildings?: Iterable<TargetBuilding>;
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
  let object: TargetBuilding | null = null;
  for (const b of q.buildings ?? []) {
    const box = BOXES[b.type];
    if (!box || b.record.carried === true || b.record.placing === true) continue;
    const o = b.origin ?? { x: num(b.record, 'ox'), y: num(b.record, 'oy'), z: num(b.record, 'oz') };
    const at = rayBox(
      from,
      dir,
      { x: o.x + box.mins.x, y: o.y + box.mins.y, z: o.z + box.mins.z },
      { x: o.x + box.maxs.x, y: o.y + box.maxs.y, z: o.z + box.maxs.z },
    );
    if (at !== null && at < bestAt) {
      object = b;
      best = null;
      bestAt = at;
    }
  }
  if (!best && !object) return null;
  const hit = { x: from.x + dir.x * bestAt, y: from.y + dir.y * bestAt, z: from.z + dir.z * bestAt };
  if (q.blocked(from, hit)) return null;
  const mine = looksLike(q.localTeam, q.local);
  const readsAll = !!q.anyone || q.localTeam === TEAM_SPECTATOR || q.localCls === TF_CLASS_SPY;
  if (object) {
    const team = num(object.record, 'team');
    if (!readsAll && team !== mine) return null;
    return buildingTarget(object, q.nameOf);
  }
  if (!best) return null;

  const r = best.record;
  const team = num(r, 'team');
  const enemy = q.localTeam >= 2 && team !== q.localTeam;
  if (enemy && (recordHasCond(r, TF_COND.STEALTHED) || recordHasCond(r, TF_COND.STEALTHED_BLINK))) return null;
  if (!readsAll && enemy && looksLike(team, r) !== mine) return null;
  return playerTarget(best, q.localTeam, q.nameOf);
}

/** A player's target ID, as the local team reads it. */
export function playerTarget(p: TargetPlayer, localTeam: number, nameOf: (id: number) => string | undefined): HudTarget {
  const r = p.record;
  const team = num(r, 'team');
  const enemy = localTeam >= 2 && team !== localTeam;
  const disguised = recordHasCond(r, TF_COND.DISGUISED);
  if (enemy && disguised) {
    // Read as whoever they are disguised as, with the health of the disguise; a Medic's charge reads 0.
    const cls = num(r, 'disguiseClass');
    const max = CLASS_DATA[cls]?.maxHealth ?? 125;
    return {
      id: p.id,
      name: nameOf(num(r, 'disguiseTarget')) ?? nameOf(p.id) ?? CLASS_NAMES[cls] ?? '',
      team: num(r, 'disguiseTeam'),
      cls,
      health: max,
      maxHealth: max,
      maxBuffed: maxBuffedHealth(max),
      uber: cls === TF_CLASS_MEDIC ? 0 : null,
    };
  }
  const cls = num(r, 'cls');
  const maxHealth = Math.max(1, num(r, 'maxHealth', 1));
  return {
    id: p.id,
    name: nameOf(p.id) ?? CLASS_NAMES[cls] ?? '',
    team,
    cls,
    health: Math.max(0, Math.round(num(r, 'health'))),
    maxHealth,
    maxBuffed: maxBuffedHealth(maxHealth),
    uber: cls === TF_CLASS_MEDIC ? num(r, 'uber') / 100 : null,
    ...(disguised ? { disguisedAs: { cls: num(r, 'disguiseClass'), enemy: num(r, 'disguiseTeam') !== team } } : {}),
  };
}

function buildingTarget(b: TargetBuilding, nameOf: (id: number) => string | undefined): HudTarget {
  const r = b.record;
  const kind: HudBuildingKind =
    b.type === 'sentrygun' ? 'sentry' : b.type === 'dispenser' ? 'dispenser' : num(r, 'objectMode') === 1 ? 'exit' : 'entrance';
  return {
    id: b.id,
    name: nameOf(num(r, 'owner', -1)) ?? '',
    team: num(r, 'team'),
    cls: 0,
    health: Math.max(0, Math.ceil(num(r, 'health'))),
    maxHealth: Math.max(1, num(r, 'maxHealth', 1)),
    uber: null,
    object: {
      kind,
      level: num(r, 'level', 1),
      upgradeMetal: num(r, 'upgradeMetal'),
      upgradeMetalRequired: num(r, 'upgradeMetalRequired', 200),
    },
  };
}

/** `CSecondaryTargetID::CalculateTargetIndex`: whom the player heals, else the teammate healing him. */
export function secondTarget(
  localId: number,
  local: NetRecord | null | undefined,
  players: Iterable<TargetPlayer>,
  nameOf: (id: number) => string | undefined,
): HudTarget | null {
  if (!local || num(local, 'lifeState', 1) !== 0) return null;
  const team = num(local, 'team');
  const healing = num(local, 'healTarget', -1);
  let healer: TargetPlayer | null = null;
  for (const p of players) {
    if (p.id === localId) continue;
    if (healing > 0 && p.id === healing) return { ...playerTarget(p, team, nameOf), heals: 'target' };
    if (num(p.record, 'healTarget', -1) === localId && num(p.record, 'lifeState', 1) === 0) healer = p;
  }
  return healer ? { ...playerTarget(healer, team, nameOf), heals: 'healer' } : null;
}

/** The point the health icon hangs over: the top of the hull and `tf_healthicon_height_offset`. */
export const headOf = (p: TargetPlayer): Vec3 => {
  const o = p.origin ?? { x: num(p.record, 'ox'), y: num(p.record, 'oy'), z: num(p.record, 'oz') };
  return { x: o.x, y: o.y, z: o.z + 82 + 10 };
};
