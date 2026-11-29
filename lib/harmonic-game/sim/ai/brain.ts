/**
 * The enemy brain (plan H2.2): a small state machine that decides where to be and whom to face.
 * It does not shoot — the NPC's weapon code (`npc.ts`, `meridian.ts`) fires when the brain is in
 * `engage` with a line of sight and `canShoot()` is true.
 *
 *   idle ──sees──▶ alert ──reaction──▶ engage ──hurt / bursts──▶ cover ──hidden──▶ engage
 *     ▲              │ no sight                  │ sight lost                │
 *     │              ▼                           ▼                           ▼
 *   return ◀──── search ◀───────────────────────┘                        (no cover: engage)
 *
 * Information reaches an idle NPC three ways: its own senses (`Senses`, computed by the host from
 * a view cone + line-of-sight trace), the squad (`onSquadInfo`) and gunshots (`hear`). The latter
 * two send it searching at the shared position instead of straight into combat.
 */
import { copy, distance, vec3, type Vec3 } from '../../../tf2-game/core/vec';
import {
  ALERT_TIMEOUT,
  COVER_AFTER_BURSTS,
  COVER_ARRIVE_RADIUS,
  COVER_HIDE_TIME,
  COVER_HURT_THRESHOLD,
  COVER_HURT_WINDOW,
  COVER_REACTION,
  COVER_TRAVEL_TIMEOUT,
  LOSE_SIGHT_TIME,
  RETURN_ARRIVE_RADIUS,
  SEARCH_TIME,
  type EnemyProfile,
} from './constants';

export type BrainState = 'idle' | 'alert' | 'engage' | 'cover' | 'search' | 'return';

export interface Senses {
  /** The player is in the view cone (or very close), in range, with a clear line. */
  sees: boolean;
  dist: number;
  /** The player's centre (aim point). */
  target: Vec3;
  /** The player's feet (where to walk to). */
  feet: Vec3;
  playerDead: boolean;
}

export type MoveStatus = 'idle' | 'moving' | 'arrived' | 'failed';

/** What the brain asks of the body. */
export interface BrainHost {
  readonly now: number;
  readonly profile: EnemyProfile;
  readonly origin: Vec3;
  readonly home: Vec3;
  readonly senses: Senses;
  /** Seconds from first sight to first shot for this individual. */
  readonly reactionDelay: number;
  /** Walk/run toward a point (re-planned as needed); a stationary body ignores it. */
  goTo(pos: Vec3, run: boolean): void;
  stopMoving(): void;
  moveStatus(): MoveStatus;
  /** Turn to face a point (null: stop turning to a point). */
  face(pos: Vec3 | null): void;
  /** Sweep the facing side to side (searching). */
  sweep(on: boolean): void;
  /** A hiding spot for the current threat (claimed for this NPC), or null. */
  findCover(): Vec3 | null;
  releaseCover(): void;
  startReload(): void;
  clipFraction(): number;
  /** The state changed (outputs, events, anims). */
  onState(from: BrainState, to: BrainState): void;
  /** Tell the squad where the player is. */
  shareInfo(pos: Vec3): void;
}

interface Hurt {
  t: number;
  amount: number;
}

export class Brain {
  state: BrainState = 'idle';
  stateSince = 0;
  asleep = false;
  lastKnown: Vec3 | null = null;
  lastKnownTime = -Infinity;
  lastSeen = -Infinity;
  /** Bursts fired since the last time under cover. */
  bursts = 0;
  /** No shot before this time (reaction, pop-out delay). */
  shootAllowedAt = 0;
  private informed = false;
  private reaction = 0;
  private hideUntil = 0;
  private hiding = false;
  private searchArrivedAt = -1;
  private hurts: Hurt[] = [];

  constructor(private readonly host: BrainHost) {}

  private enter(to: BrainState, quick = false): void {
    const from = this.state;
    if (from === to) return;
    const now = this.host.now;
    this.state = to;
    this.stateSince = now;
    this.hiding = false;
    this.searchArrivedAt = -1;
    this.host.sweep(false);
    if (to === 'alert') this.reaction = this.host.reactionDelay * (quick ? 0.4 : 1);
    if (to === 'engage' && from === 'alert') this.shootAllowedAt = now;
    if (to === 'cover') this.hideUntil = 0;
    if (to === 'idle') {
      this.informed = false;
      this.bursts = 0;
      this.host.releaseCover();
    }
    this.host.onState(from, to);
  }

  /** Wake from sleep (input) — also forgets nothing. */
  wake(): void {
    this.asleep = false;
  }

  /** Forces the NPC to know where the player is and fight (SetEnemy, a squad order). */
  forceEngage(pos: Vec3): void {
    this.noteKnown(pos, this.host.now);
    this.asleep = false;
    this.informed = true;
    this.enter('alert', true);
    if (this.state === 'alert') this.reaction = 0;
  }

  private noteKnown(pos: Vec3, time: number): void {
    if (time < this.lastKnownTime) return;
    this.lastKnown = copy(this.lastKnown ?? vec3(), pos);
    this.lastKnownTime = time;
  }

  /** The squad (or a gunshot) says the player is at `pos`. */
  onSquadInfo(pos: Vec3, time: number): void {
    if (this.asleep) return;
    this.noteKnown(pos, time);
    if (this.state === 'idle' || this.state === 'return' || this.state === 'search') {
      this.informed = true;
      this.enter('alert');
    }
  }

  /** A gunshot/noise from the player at `pos`. */
  hear(pos: Vec3): void {
    if (this.asleep) return;
    this.onSquadInfo(pos, this.host.now);
    this.host.shareInfo(pos);
  }

  /** The NPC was hurt (by the player at `from`). */
  hurt(amount: number, from: Vec3): void {
    this.hurts.push({ t: this.host.now, amount });
    if (this.asleep) this.asleep = false;
    this.noteKnown(from, this.host.now);
    if (this.state === 'idle' || this.state === 'return' || this.state === 'search') {
      this.informed = true;
      this.enter('alert', true);
      this.host.shareInfo(from);
    }
  }

  private recentHurt(): number {
    const cutoff = this.host.now - COVER_HURT_WINDOW;
    this.hurts = this.hurts.filter((h) => h.t >= cutoff);
    let sum = 0;
    for (const h of this.hurts) sum += h.amount;
    return sum;
  }

  /** The body completed a burst. */
  noteBurst(): void {
    this.bursts++;
  }

  /** True when the weapon may fire this tick. */
  canShoot(): boolean {
    return (
      this.state === 'engage' &&
      this.host.senses.sees &&
      !this.host.senses.playerDead &&
      this.host.now >= this.shootAllowedAt
    );
  }

  update(): void {
    if (this.asleep) return;
    const h = this.host;
    const now = h.now;
    const s = h.senses;
    if (s.playerDead) {
      if (this.state !== 'idle' && this.state !== 'return') this.enter('return');
    } else if (s.sees) {
      this.noteKnown(s.feet, now);
      this.lastSeen = now;
      h.shareInfo(s.feet);
    }

    switch (this.state) {
      case 'idle':
        if (s.sees && !s.playerDead) this.enter('alert');
        break;

      case 'alert': {
        h.stopMoving();
        if (this.lastKnown) h.face(this.lastKnown);
        const waited = now - this.stateSince;
        if (s.sees && waited >= this.reaction) this.enter('engage');
        else if (!s.sees) {
          if (this.informed && waited >= this.reaction) this.enter('search');
          else if (waited >= ALERT_TIMEOUT) this.enter(this.lastKnown ? 'search' : 'return');
        }
        break;
      }

      case 'engage':
        this.engage(s);
        break;

      case 'cover':
        this.cover();
        break;

      case 'search': {
        if (s.sees) {
          this.enter('alert');
          break;
        }
        if (this.lastKnown && this.searchArrivedAt < 0) {
          h.goTo(this.lastKnown, false);
          const st = h.moveStatus();
          if (st === 'arrived' || st === 'failed' || st === 'idle') {
            this.searchArrivedAt = now;
            h.stopMoving();
            h.sweep(true);
          }
        } else if (this.searchArrivedAt < 0) {
          this.searchArrivedAt = now;
          h.sweep(true);
        } else if (now - this.searchArrivedAt >= SEARCH_TIME) {
          this.enter('return');
        }
        break;
      }

      case 'return': {
        if (s.sees) {
          this.enter('alert');
          break;
        }
        h.goTo(h.home, false);
        const st = h.moveStatus();
        if (st === 'failed' || distance(h.origin, h.home) <= RETURN_ARRIVE_RADIUS || st === 'idle')
          this.enter('idle');
        break;
      }
    }
  }

  private engage(s: Senses): void {
    const h = this.host;
    const p = h.profile;
    const now = h.now;
    if (s.sees) {
      h.face(s.target);
      if (p.stationary) h.stopMoving();
      else if (p.advances) {
        if (s.dist > p.holdRange) h.goTo(s.feet, false);
        else h.stopMoving();
      } else if (s.dist > p.holdRange) h.goTo(s.feet, true);
      else h.stopMoving();
      if (
        p.usesCover &&
        (this.recentHurt() >= COVER_HURT_THRESHOLD || this.bursts >= COVER_AFTER_BURSTS)
      ) {
        const spot = h.findCover();
        if (spot) {
          this.coverSpot = spot;
          this.coverStart = now;
          this.enter('cover');
        } else {
          this.bursts = 0;
          this.hurts = [];
        }
      }
      return;
    }
    const lost = now - this.lastSeen;
    if (lost > LOSE_SIGHT_TIME) {
      this.enter('search');
      return;
    }
    if (this.lastKnown && !p.stationary) h.goTo(this.lastKnown, true);
    else if (this.lastKnown) h.face(this.lastKnown);
  }

  private coverSpot: Vec3 | null = null;
  private coverStart = 0;

  private cover(): void {
    const h = this.host;
    const now = h.now;
    if (!this.hiding) {
      if (!this.coverSpot) return this.leaveCover();
      h.goTo(this.coverSpot, true);
      const st = h.moveStatus();
      const near = distance(h.origin, this.coverSpot) <= COVER_ARRIVE_RADIUS;
      if (near || st === 'arrived') {
        this.hiding = true;
        this.hideUntil = now + COVER_HIDE_TIME;
        h.stopMoving();
        if (h.clipFraction() < 1) h.startReload();
      } else if (st === 'failed' || now - this.coverStart > COVER_TRAVEL_TIMEOUT) {
        this.leaveCover();
      }
      return;
    }
    if (this.lastKnown) h.face(this.lastKnown);
    if (now >= this.hideUntil) this.leaveCover();
  }

  private leaveCover(): void {
    this.bursts = 0;
    this.hurts = [];
    this.coverSpot = null;
    this.host.releaseCover();
    this.enter('engage');
    this.shootAllowedAt = this.host.now + COVER_REACTION;
    this.lastSeen = Math.max(this.lastSeen, this.host.now - LOSE_SIGHT_TIME * 0.5);
  }
}
