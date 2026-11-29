/**
 * A squad (plan H2.2): the members that share a name. They share the last known position of the
 * player, and share the right to shoot — at most `SQUAD_MAX_SHOOTERS` fire at once (a token held
 * for a burst plus `SQUAD_SHOOTER_HOLD`), which is what keeps a three-trooper fight readable.
 * They also claim cover nodes so two never hide in the same spot.
 */
import { copy, distance, vec3, type Vec3 } from '../../../tf2-game/core/vec';
import { SQUAD_MAX_SHOOTERS, SQUAD_SHARE_RADIUS, SQUAD_SHOOTER_HOLD } from './constants';

/** What a squad needs from a member (`HarmonicNpc` implements it). */
export interface SquadMember {
  readonly id: number;
  readonly removed: boolean;
  readonly dead: boolean;
  readonly origin: Vec3;
  /** Told where the player was last seen/heard. */
  onSquadInfo(pos: Vec3, time: number, from: SquadMember): void;
}

export class Squad {
  readonly members = new Set<SquadMember>();
  lastKnown: { pos: Vec3; time: number } | null = null;
  private readonly shooters = new Map<number, number>();
  private readonly cover = new Map<number, number>();

  constructor(readonly name: string) {}

  join(m: SquadMember): void {
    this.members.add(m);
  }

  leave(m: SquadMember): void {
    this.members.delete(m);
    this.shooters.delete(m.id);
    this.releaseCover(m.id);
  }

  private alive(): SquadMember[] {
    return [...this.members].filter((m) => !m.removed && !m.dead);
  }

  /** Records a sighting/sound and tells every other living member within range. */
  share(pos: Vec3, time: number, from: SquadMember): void {
    this.lastKnown = { pos: copy(vec3(), pos), time };
    for (const m of this.alive()) {
      if (m === from || distance(m.origin, from.origin) > SQUAD_SHARE_RADIUS) continue;
      m.onSquadInfo(pos, time, from);
    }
  }

  /** The number of members currently holding a shooter token. */
  shooterCount(now: number): number {
    let n = 0;
    for (const [id, until] of this.shooters) {
      if (until > now) n++;
      else this.shooters.delete(id);
    }
    return n;
  }

  /**
   * Asks to fire a burst lasting `duration`. Granted when a slot is free (or already held);
   * the token is kept `SQUAD_SHOOTER_HOLD` past the burst.
   */
  requestShot(id: number, now: number, duration: number): boolean {
    const held = (this.shooters.get(id) ?? 0) > now;
    if (!held && this.shooterCount(now) >= SQUAD_MAX_SHOOTERS) return false;
    this.shooters.set(id, now + duration + SQUAD_SHOOTER_HOLD);
    return true;
  }

  releaseShot(id: number): void {
    this.shooters.delete(id);
  }

  /** Node indices held by members other than `except`. */
  claimedCover(except: number): Set<number> {
    const out = new Set<number>();
    for (const [node, id] of this.cover) if (id !== except) out.add(node);
    return out;
  }

  claimCover(node: number, id: number): void {
    this.releaseCover(id);
    this.cover.set(node, id);
  }

  releaseCover(id: number): void {
    for (const [node, owner] of this.cover) if (owner === id) this.cover.delete(node);
  }
}
