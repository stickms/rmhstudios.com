/**
 * A HUD test's two bots (`MatchOptions.hudTest`, the HUD editor's live mode): one on the player's team
 * and one against them, so target ID, the kill feed, damage numbers and the scoreboard all have
 * something to show. They stand still, look at the player, and are put in front of them each time
 * anyone spawns, a friend to the left and an enemy to the right.
 */
import {
  MASK_PLAYERSOLID,
  TF_CLASS_HEAVYWEAPONS,
  TF_CLASS_MEDIC,
  TF_TEAM_BLUE,
  TF_TEAM_RED,
} from '../core/constants';
import type { Vec3 } from '../core/vec';
import { emptyTrace, emptyUserCmd, type UserCmd } from '../core/types';
import { COLLISION_GROUP_PLAYER } from '../sim/entity';
import type { Player } from '../sim/player';
import type { GameWorld } from '../sim/world';
import type { BotBrain } from './tf2-match-host';

/** How far in front of the player the bots stand, and how far apart (units), nearest choice last. */
const PLACES: readonly { ahead: number; side: number }[] = [
  { ahead: 260, side: 70 },
  { ahead: 180, side: 60 },
  { ahead: 130, side: 50 },
  { ahead: 260, side: 160 },
  { ahead: 90, side: 90 },
];
/** Turned from where the player looks when nothing ahead is free (degrees). */
const TURNS: readonly number[] = [0, 40, -40, 90, -90, 180];
/** The furthest floor below the player a bot may be put on. */
const DROP_MAX = 128;
const RISE = 18;
const RAD = Math.PI / 180;

/** Stands still and faces `target` (the player), as a bot waiting to be looked at. */
export class FacePlayerBrain implements BotBrain {
  constructor(private readonly target: () => Player | null) {}

  think(_world: GameWorld, player: Player): UserCmd {
    const cmd = emptyUserCmd();
    cmd.viewAngles.x = 0;
    cmd.viewAngles.y = player.eyeAngles.y;
    const t = this.target();
    if (t?.alive) {
      const dx = t.origin.x - player.origin.x;
      const dy = t.origin.y - player.origin.y;
      if (dx || dy) cmd.viewAngles.y = Math.atan2(dy, dx) / RAD;
    }
    return cmd;
  }
}

/** The two bots: who they are and which team they are on for a player on `team`. */
export const HUD_TEST_BOTS = [
  { role: 'friend', cls: TF_CLASS_MEDIC, className: 'medic', name: 'Friendly Bot' },
  { role: 'enemy', cls: TF_CLASS_HEAVYWEAPONS, className: 'heavy', name: 'Enemy Bot' },
] as const;

export type HudTestRole = (typeof HUD_TEST_BOTS)[number]['role'];

export function hudTestTeam(role: HudTestRole, playerTeam: number): number {
  const mine = playerTeam === TF_TEAM_BLUE ? TF_TEAM_BLUE : TF_TEAM_RED;
  if (role === 'friend') return mine;
  return mine === TF_TEAM_RED ? TF_TEAM_BLUE : TF_TEAM_RED;
}

/** A free spot for `bot`, standing on the floor in view of `player`, or null. */
export function placeInFront(
  world: GameWorld,
  player: Player,
  bot: Player,
  side: 1 | -1,
  lookYaw = player.eyeAngles.y,
): Vec3 | null {
  const tr = emptyTrace();
  const { min, max } = bot.hull;
  const from = { x: player.origin.x, y: player.origin.y, z: player.origin.z + RISE };
  const filter = world.entityFilterObject(player, COLLISION_GROUP_PLAYER);
  for (const turn of TURNS) {
    const yaw = (lookYaw + turn) * RAD;
    const fx = Math.cos(yaw);
    const fy = Math.sin(yaw);
    for (const p of PLACES) {
      const to = {
        x: from.x + fx * p.ahead - fy * p.side * side,
        y: from.y + fy * p.ahead + fx * p.side * side,
        z: from.z,
      };
      // A clear walk from the player's hull, then down to a floor.
      world.traceHull(from, to, min, max, MASK_PLAYERSOLID, filter.fn, tr);
      if (tr.startSolid || tr.fraction < 1) continue;
      world.traceHull(to, { x: to.x, y: to.y, z: to.z - RISE - DROP_MAX }, min, max, MASK_PLAYERSOLID, filter.fn, tr);
      if (tr.startSolid || tr.fraction >= 1) continue;
      return { x: tr.endPos.x, y: tr.endPos.y, z: tr.endPos.z + 0.1 };
    }
  }
  return null;
}

/**
 * Keeps the two bots on their teams and puts them in front of the player: once each time the player
 * spawns, and once each time a bot does. A spot that is not free is tried again a moment later.
 */
export class HudTestDirector {
  private playerWasAlive = false;
  private lookYaw = 0;
  private readonly waiting = new Map<HudTestRole, number>();
  private readonly wasAlive = new Map<HudTestRole, boolean>();

  constructor(
    private readonly human: () => Player | null,
    private readonly bot: (role: HudTestRole) => Player | null,
  ) {}

  /** Before the world's step. */
  tick(world: GameWorld): void {
    const me = this.human();
    if (!me) return;
    const alive = me.alive;
    const respawned = alive && !this.playerWasAlive;
    this.playerWasAlive = alive;
    if (respawned) this.lookYaw = me.spawnYaw;
    for (const b of HUD_TEST_BOTS) {
      const bot = this.bot(b.role);
      if (!bot || bot.removed) continue;
      const team = hudTestTeam(b.role, me.team);
      if (bot.team !== team) {
        bot.requestTeam(team);
        bot.requestClass(b.cls);
      }
      const was = this.wasAlive.get(b.role) ?? false;
      this.wasAlive.set(b.role, bot.alive);
      if (bot.alive && !was && !respawned && !this.waiting.size) this.lookYaw = me.eyeAngles.y;
      if (respawned || (bot.alive && !was)) this.waiting.set(b.role, world.curtime);
      const due = this.waiting.get(b.role);
      if (due === undefined || due > world.curtime || !alive || !bot.alive) continue;
      const spot = placeInFront(world, me, bot, b.role === 'friend' ? 1 : -1, this.lookYaw);
      if (!spot) {
        this.waiting.set(b.role, world.curtime + 0.5);
        continue;
      }
      this.waiting.delete(b.role);
      const yaw = Math.atan2(me.origin.y - spot.y, me.origin.x - spot.x) / RAD;
      world.teleportEntity(bot, spot, { x: 0, y: yaw, z: 0 }, { x: 0, y: 0, z: 0 });
    }
  }
}
