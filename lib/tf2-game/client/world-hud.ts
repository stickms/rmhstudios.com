/**
 * What the HUD draws over things in the world: the numbers rising off a victim (`CDamageAccountPanel`), the
 * wedges that point at whoever hit the player (`CHudDamageIndicator`) and the teammates calling for a Medic
 * (`CTFMedicCallerPanel`). The event log keeps them; here they get their place on screen, once per HUD update.
 */

import type { Vec3 } from '../core/vec';
import { TF_CLASS_MEDIC, TF_CLASS_SPY } from '../core/constants';
import { TF_COND } from '../sim/conditions';
import type { NetRecord } from '../sim/net-schema';
import { recordHasCond } from './hud-adapter';
import type { HudCaller, HudDamageNumber, HudHurt } from './hud-state';
import { CALLER_SECONDS, projectPoint, type ViewFrustum } from './project';
import type { TargetPlayer } from './target-id';

/** `delta_lifetime`, and how far a number rises in it. */
const NUMBER_SECONDS = 1.5;
const NUMBER_RISE = 32;
/** The caller's mark is 18 units over the head attachment. */
const CALLER_HEIGHT = 75 + 18;

const DEG = 180 / Math.PI;
const num = (r: NetRecord, k: string, d = 0): number => (typeof r[k] === 'number' ? (r[k] as number) : d);

/** The numbers with their places; one behind the player is left out until he turns. */
export const placeNumbers = (
  numbers: readonly HudDamageNumber[],
  view: ViewFrustum,
  now: number,
  still: boolean,
): HudDamageNumber[] =>
  numbers.flatMap((d) => {
    if (!d.world) return [d];
    const up = still ? 0 : NUMBER_RISE * Math.max(0, Math.min(1, (now - d.at) / NUMBER_SECONDS));
    const screen = projectPoint(view, { x: d.world.x, y: d.world.y, z: d.world.z + up });
    return screen ? [{ ...d, screen }] : [];
  });

/** Degrees clockwise from straight ahead of a direction in the world. */
export function bearing(dir: { x: number; y: number }, yaw: number): number {
  const a = yaw - Math.atan2(dir.y, dir.x) * DEG;
  return ((((a + 180) % 360) + 360) % 360) - 180;
}

/** Each hit's wedge, turned to where it came from as the player looks now. */
export const placeHurts = (hurts: readonly HudHurt[], yaw: number): HudHurt[] =>
  hurts.map((h) => ({ ...h, angle: bearing(h.dir, yaw) }));

export interface CallerQuery {
  calls: readonly { player: number; at: number }[];
  players: readonly TargetPlayer[];
  /** The local player's record. */
  me: NetRecord | null | undefined;
  view: ViewFrustum;
  now: number;
  blocked: (from: Vec3, to: Vec3) => boolean;
}

/** The callers a living Medic is pointed to: off the screen, or behind something. */
export function placeCallers(q: CallerQuery): HudCaller[] {
  const { me, view } = q;
  if (!me || num(me, 'cls') !== TF_CLASS_MEDIC || num(me, 'lifeState', 1) !== 0) return [];
  const team = num(me, 'team');
  const out: HudCaller[] = [];
  for (const call of q.calls) {
    const p = q.players.find((x) => x.id === call.player);
    if (!p || q.now - call.at > CALLER_SECONDS || num(me, 'healTarget', -1) === p.id) continue;
    const r = p.record;
    if (num(r, 'lifeState', 1) !== 0) continue;
    // An enemy Spy may call while he passes for one of the team.
    if (num(r, 'team') !== team) {
      const fooled =
        num(r, 'cls') === TF_CLASS_SPY && recordHasCond(r, TF_COND.DISGUISED) && num(r, 'disguiseTeam') === team && !recordHasCond(r, TF_COND.STEALTHED);
      if (!fooled) continue;
    }
    const o = p.origin ?? { x: num(r, 'ox'), y: num(r, 'oy'), z: num(r, 'oz') };
    const at = { x: o.x, y: o.y, z: o.z + CALLER_HEIGHT };
    const screen = projectPoint(view, at);
    // Off the screen when the middle of its panel (56 units wide of 640) would be cut by an edge.
    const on = !!screen && screen.y >= 0 && screen.y <= 1 && screen.x >= 28 / 640 && screen.x <= 1 - 28 / 640;
    if (on && !q.blocked(at, view.eye)) continue;
    const dir = { x: at.x - view.eye.x, y: at.y - view.eye.y };
    const angle = bearing(dir, view.angles.y);
    const d2 = dir.x ** 2 + dir.y ** 2 + (o.z - num(me, 'oz')) ** 2;
    out.push({
      id: p.id,
      screen: on ? screen : null,
      angle,
      scale: 1 - 0.5 * Math.min(1, d2 / 4e6),
      hurt: Math.max(0, Math.min(1, 1 - num(r, 'health') / Math.max(1, num(r, 'maxHealth', 1)))),
      burning: recordHasCond(r, TF_COND.BURNING),
      bleeding: recordHasCond(r, TF_COND.BLEEDING),
    });
  }
  return out;
}
