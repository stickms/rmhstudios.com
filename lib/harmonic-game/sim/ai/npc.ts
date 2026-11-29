/**
 * `HarmonicNpc` — the enemy base (plan H2.2; H2.3's Unstrung build on it too).
 *
 * A damageable CONTENTS_MONSTER box with a brain. Each tick (`simulate`): perceive (view cone +
 * line-of-sight trace from the eyes, every `PERCEPTION_INTERVAL`), run the `Brain`, walk the
 * current path, turn, fire (`combatThink`), pick the animation. Dying plays `die`, removes the
 * box (non-solid) and fires `OnDeath`.
 *
 * Keys: `health`, `squad` (shared name, default "default"), `model`, `startasleep` (also
 * spawnflag 1). Outputs: `OnAlert` (left idle), `OnHurt`, `OnDeath`. Inputs: `Wake`, `Sleep`,
 * `SetEnemy` (fight now), `Kill`.
 *
 * Subclasses set `profile` and may override `combatThink()`, `modifyDamage()`, `onDeath()`.
 */
import { CONTENTS_MONSTER, MASK_NPCSOLID, MASK_SHOT } from '../../../tf2-game/core/constants';
import { emptyTrace } from '../../../tf2-game/core/types';
import { angleDiff, copy, distance, normalize, vec3, type Vec3 } from '../../../tf2-game/core/vec';
import type { DamageInfo } from '../../../tf2-game/sim/damage';
import {
  COLLISION_GROUP_NPC,
  DAMAGE_NO,
  DAMAGE_YES,
  MOVETYPE_STEP,
  SOLID_BBOX,
  type Entity,
} from '../../../tf2-game/sim/entity';
import { SpEntity } from '../../../sp-game/entities/base';
import { hash01 } from '../../assets/rng';
import { harmonicSounds } from '../../audio/events';
import { harmonicSim } from '../index';
import { spreadOffset } from '../weapons';
import { Brain, type BrainHost, type BrainState, type MoveStatus, type Senses } from './brain';
import {
  AIM_TOLERANCE,
  FLINCH_COOLDOWN,
  FLINCH_MIN_DAMAGE,
  FLINCH_TIME,
  HEARING_GUNSHOT_RADIUS,
  NPC_GRAVITY,
  NPC_HULL_HALF_WIDTH,
  NPC_HULL_HEIGHT,
  NPC_EYE_HEIGHT,
  NPC_MUZZLE_FORWARD,
  NPC_MUZZLE_HEIGHT,
  NPC_REPATH_INTERVAL,
  NPC_STUCK_TICKS,
  NPC_TURN_RATE,
  PERCEPTION_INTERVAL,
  REACTION_DELAY,
  REACTION_JITTER,
  SEARCH_SWEEP_RATE,
  SENSE_RADIUS,
  TARGET_CENTER_HEIGHT,
  VIEW_HALF_ANGLE,
  type EnemyProfile,
} from './constants';
import { mapBlocks, pickCover } from './cover';
import { dropToFloor, PathFollower, stepMove } from './nav';
import { enemyAi, type EnemyAi } from './service';
import type { Squad, SquadMember } from './squad';

const NPC_SEED = 0x6e70c5;
/** Seconds of lost sight before the accuracy ramp resets. */
const RAMP_RESET = 1.5;
/** A goal that moved less than this keeps the current path. */
const GOAL_EPS = 64;
/** Seconds after a step during which the NPC counts as moving (spread, animation). */
const MOVING_GRACE = 0.12;
const SWEEP_HALF_ARC = 60;
const DEG = 180 / Math.PI;

const trace = emptyTrace();
const muzzleTmp = vec3();
const aimTmp = vec3();
const dirTmp = vec3();

/** Distance along a ray to the box [bmin, bmax], or null (slab test). */
export function rayBoxDistance(o: Vec3, d: Vec3, bmin: Vec3, bmax: Vec3): number | null {
  let t0 = 0;
  let t1 = Infinity;
  for (const a of ['x', 'y', 'z'] as const) {
    if (Math.abs(d[a]) < 1e-9) {
      if (o[a] < bmin[a] || o[a] > bmax[a]) return null;
    } else {
      let a0 = (bmin[a] - o[a]) / d[a];
      let a1 = (bmax[a] - o[a]) / d[a];
      if (a0 > a1) [a0, a1] = [a1, a0];
      t0 = Math.max(t0, a0);
      t1 = Math.min(t1, a1);
      if (t0 > t1) return null;
    }
  }
  return t0;
}

export abstract class HarmonicNpc extends SpEntity implements SquadMember, BrainHost {
  abstract readonly profile: EnemyProfile;
  contents = CONTENTS_MONSTER;
  dead = false;
  readonly brain = new Brain(this);
  readonly home = vec3();
  homeYaw = 0;
  reactionDelay = REACTION_DELAY;
  readonly senses: Senses = {
    sees: false,
    dist: Infinity,
    target: vec3(),
    feet: vec3(),
    playerDead: false,
  };

  // Movement.
  private readonly follower = new PathFollower();
  private moveGoal: Vec3 | null = null;
  private moveRun = false;
  private status: MoveStatus = 'idle';
  private lastPlanAt = -Infinity;
  private stuckTicks = 0;
  protected lastMovedAt = -Infinity;
  private velZ = 0;
  private facePoint: Vec3 | null = null;
  private sweeping = false;
  private sweepBase = 0;
  private sweepOffset = 0;
  private sweepDir = 1;
  private nextPerceiveAt = 0;

  // Weapon.
  clip = 0;
  protected reloadingUntil = 0;
  protected burstLeft = 0;
  protected nextRoundAt = 0;
  protected nextBurstAt = 0;
  protected shotCount = 0;
  protected fireAnimUntil = 0;
  private sightSince = -1;
  private sightLostAt = -1;
  private flinchUntil = 0;
  private nextFlinchAt = 0;

  private aiService: EnemyAi | null = null;
  squadRef: Squad | null = null;

  get ai(): EnemyAi {
    return (this.aiService ??= enemyAi(this.sp));
  }

  get now(): number {
    return this.world.curtime;
  }

  get squad(): Squad {
    return this.squadRef!;
  }

  override spawn(): void {
    super.spawn();
    if (!this.model) this.model = this.kvString('model') || this.profile.model;
    this.solid = SOLID_BBOX;
    this.moveType = MOVETYPE_STEP;
    this.collisionGroup = COLLISION_GROUP_NPC;
    this.mins.x = this.mins.y = -NPC_HULL_HALF_WIDTH;
    this.maxs.x = this.maxs.y = NPC_HULL_HALF_WIDTH;
    this.mins.z = 0;
    this.maxs.z = NPC_HULL_HEIGHT;
    this.health = this.kvNumber('health', 0) || this.profile.health;
    this.maxHealth = this.health;
    this.takeDamage = DAMAGE_YES;
    this.clip = this.profile.weapon.clip;
    this.sp.collision.addBox(this);
    dropToFloor(this.sp, this, this.origin);
    copy(this.home, this.origin);
    this.homeYaw = this.angles.y;
    this.reactionDelay = REACTION_DELAY + hash01(NPC_SEED, this.id, 7) * REACTION_JITTER;
    this.nextPerceiveAt = this.world.curtime + (this.id % 7) * 0.013;
    const ai = this.ai;
    this.squadRef = ai.squad(this.kvString('squad') || 'default');
    this.squadRef.join(this);
    ai.npcs.add(this);
    if (this.spawnflags & 1 || this.kvNumber('startasleep', 0)) this.brain.asleep = true;
    this.playAnim('idle', true);
  }

  isNPC(): boolean {
    return true;
  }

  override isSolid(): boolean {
    return !this.dead && !this.removed;
  }

  override eyePosition(out: Vec3): Vec3 {
    out.x = this.origin.x;
    out.y = this.origin.y;
    out.z = this.origin.z + NPC_EYE_HEIGHT;
    return out;
  }

  /** The muzzle: in front of the chest. */
  muzzlePosition(out: Vec3): Vec3 {
    const yaw = this.angles.y / DEG;
    out.x = this.origin.x + Math.cos(yaw) * NPC_MUZZLE_FORWARD;
    out.y = this.origin.y + Math.sin(yaw) * NPC_MUZZLE_FORWARD;
    out.z = this.origin.z + NPC_MUZZLE_HEIGHT;
    return out;
  }

  // ─── Squad / hearing ────────────────────────────────────────────────────────────────────────

  onSquadInfo(pos: Vec3, time: number): void {
    this.brain.onSquadInfo(pos, time);
  }

  hearNoise(pos: Vec3): void {
    if (distance(pos, this.origin) <= HEARING_GUNSHOT_RADIUS) this.brain.hear(pos);
  }

  shareInfo(pos: Vec3): void {
    this.squad.share(pos, this.now, this);
  }

  // ─── The tick ───────────────────────────────────────────────────────────────────────────────

  simulate(): void {
    this.ai.bind();
    if (this.dead) {
      this.updateAnim();
      return;
    }
    if (this.now >= this.nextPerceiveAt) {
      this.nextPerceiveAt = this.now + PERCEPTION_INTERVAL;
      this.perceive();
    }
    this.facePoint = null;
    this.brain.update();
    this.move();
    this.turn();
    this.settle();
    this.trackSight();
    this.updateWeapon();
    this.updateAnim();
  }

  // ─── Perception ─────────────────────────────────────────────────────────────────────────────

  private perceive(): void {
    const p = this.sp.player;
    const s = this.senses;
    s.playerDead = p.dead;
    s.target.x = p.origin.x;
    s.target.y = p.origin.y;
    s.target.z = p.origin.z + TARGET_CENTER_HEIGHT;
    copy(s.feet, p.origin);
    s.sees = false;
    if (p.dead || this.brain.asleep) {
      s.dist = Infinity;
      return;
    }
    const eye = this.eyePosition(muzzleTmp);
    const dx = s.target.x - eye.x;
    const dy = s.target.y - eye.y;
    const dz = s.target.z - eye.z;
    const dist = Math.hypot(dx, dy, dz);
    s.dist = dist;
    if (dist > this.profile.sightRange) return;
    const engaged =
      this.brain.state === 'engage' || this.brain.state === 'alert' || this.brain.state === 'cover';
    if (dist > SENSE_RADIUS && !engaged) {
      const h = Math.hypot(dx, dy) || 1;
      const yaw = this.angles.y / DEG;
      const cos = (dx * Math.cos(yaw) + dy * Math.sin(yaw)) / h;
      if (cos < Math.cos(VIEW_HALF_ANGLE / DEG)) return;
    }
    // Chest first, then the head: either clear is enough.
    if (!mapBlocks(this.sp, eye, s.target)) {
      s.sees = true;
      return;
    }
    p.eyePosition(aimTmp);
    s.sees = !mapBlocks(this.sp, eye, aimTmp);
  }

  private trackSight(): void {
    const now = this.now;
    if (this.senses.sees) {
      if (this.sightSince < 0) this.sightSince = now;
      this.sightLostAt = -1;
    } else if (this.sightSince >= 0) {
      if (this.sightLostAt < 0) this.sightLostAt = now;
      else if (now - this.sightLostAt > RAMP_RESET) this.sightSince = -1;
    }
  }

  // ─── BrainHost: movement ────────────────────────────────────────────────────────────────────

  goTo(pos: Vec3, run: boolean): void {
    if (this.profile.stationary || this.now < this.flinchUntil) return;
    this.moveRun = run;
    const g = this.moveGoal;
    const changed = !g || distance(g, pos) > GOAL_EPS;
    if (changed) {
      if (this.status === 'moving' && this.now < this.lastPlanAt + NPC_REPATH_INTERVAL) return;
      this.plan(pos);
    } else if (this.status === 'failed' && this.now >= this.lastPlanAt + NPC_REPATH_INTERVAL * 3) {
      this.plan(pos);
    }
  }

  private plan(pos: Vec3): void {
    this.lastPlanAt = this.now;
    this.moveGoal = copy(this.moveGoal ?? vec3(), pos);
    this.stuckTicks = 0;
    const path = this.ai.nav().findPath(this.origin, pos);
    if (!path) {
      this.follower.clear();
      this.status = 'failed';
      return;
    }
    this.follower.set(path);
    this.status = 'moving';
  }

  stopMoving(): void {
    this.follower.clear();
    this.moveGoal = null;
    this.status = 'idle';
  }

  moveStatus(): MoveStatus {
    return this.profile.stationary ? 'idle' : this.status;
  }

  get isMoving(): boolean {
    return this.now - this.lastMovedAt <= MOVING_GRACE;
  }

  private move(): void {
    if (this.status !== 'moving' || this.now < this.flinchUntil) return;
    const t = this.follower.target(this.origin);
    if (!t) {
      this.status = 'arrived';
      this.follower.clear();
      return;
    }
    const dt = this.sp.tick;
    const speed = this.moveRun ? this.profile.runSpeed : this.profile.walkSpeed;
    const dx = t.x - this.origin.x;
    const dy = t.y - this.origin.y;
    const d = Math.hypot(dx, dy);
    const step = Math.min(d, speed * dt);
    aimTmp.x = this.origin.x + (dx / d) * step;
    aimTmp.y = this.origin.y + (dy / d) * step;
    aimTmp.z = this.origin.z;
    this.moveYaw = Math.atan2(dy, dx) * DEG;
    if (stepMove(this.sp, this, this.origin, aimTmp, true)) {
      this.stuckTicks = 0;
      this.lastMovedAt = this.now;
    } else if (++this.stuckTicks > NPC_STUCK_TICKS) {
      this.status = 'failed';
      this.follower.clear();
    }
  }

  private moveYaw = 0;

  // ─── BrainHost: facing ──────────────────────────────────────────────────────────────────────

  face(pos: Vec3 | null): void {
    this.facePoint = pos;
  }

  sweep(on: boolean): void {
    if (on && !this.sweeping) {
      this.sweepBase = this.angles.y;
      this.sweepOffset = 0;
      this.sweepDir = 1;
    }
    this.sweeping = on;
  }

  /** Yaw (degrees) from the NPC to a point. */
  yawTo(p: Vec3): number {
    return Math.atan2(p.y - this.origin.y, p.x - this.origin.x) * DEG;
  }

  /** Absolute angle between the facing and the player (degrees). */
  aimError(): number {
    return Math.abs(angleDiff(this.yawTo(this.senses.target), this.angles.y));
  }

  private turn(): void {
    const dt = this.sp.tick;
    let want: number;
    const walking = this.isMoving && this.status === 'moving' && !this.profile.advances;
    if (walking) want = this.moveYaw;
    else if (this.facePoint) want = this.yawTo(this.facePoint);
    else if (this.isMoving && this.status === 'moving') want = this.moveYaw;
    else if (this.sweeping) {
      this.sweepOffset += this.sweepDir * SEARCH_SWEEP_RATE * dt;
      if (Math.abs(this.sweepOffset) > SWEEP_HALF_ARC) this.sweepDir = -this.sweepDir;
      want = this.sweepBase + this.sweepOffset;
    } else if (this.brain.state === 'idle') want = this.homeYaw;
    else return;
    const diff = angleDiff(want, this.angles.y);
    const step = NPC_TURN_RATE * dt;
    this.angles.y += Math.abs(diff) <= step ? diff : Math.sign(diff) * step;
  }

  /** Gravity: stay on the floor, fall when it goes away. */
  private settle(): void {
    const dt = this.sp.tick;
    aimTmp.x = this.origin.x;
    aimTmp.y = this.origin.y;
    aimTmp.z = this.origin.z - 1;
    this.sp.collision.traceHull(
      this.origin,
      aimTmp,
      this.mins,
      this.maxs,
      MASK_NPCSOLID,
      (id) => id !== this.id,
      trace,
    );
    if (trace.fraction < 1 || trace.startSolid) {
      this.velZ = 0;
      return;
    }
    this.velZ -= NPC_GRAVITY * dt;
    aimTmp.z = this.origin.z - Math.max(1, -this.velZ * dt);
    this.sp.collision.traceHull(
      this.origin,
      aimTmp,
      this.mins,
      this.maxs,
      MASK_NPCSOLID,
      (id) => id !== this.id,
      trace,
    );
    if (!trace.startSolid) copy(this.origin, trace.endPos);
  }

  // ─── BrainHost: cover / reload ──────────────────────────────────────────────────────────────

  findCover(): Vec3 | null {
    const p = this.sp.player;
    p.eyePosition(aimTmp);
    const nav = this.ai.nav();
    const node = pickCover({
      world: this.sp,
      nav,
      from: this.origin,
      threat: aimTmp,
      claimed: this.squad.claimedCover(this.id),
    });
    if (node < 0) return null;
    this.squad.claimCover(node, this.id);
    return copy(vec3(), nav.nodes[node].pos);
  }

  releaseCover(): void {
    this.squad.releaseCover(this.id);
  }

  clipFraction(): number {
    return this.clip / this.profile.weapon.clip;
  }

  get reloading(): boolean {
    return this.reloadingUntil > 0;
  }

  startReload(): void {
    if (this.reloading || this.clip >= this.profile.weapon.clip) return;
    this.reloadingUntil = this.now + this.profile.weapon.reloadTime;
    this.burstLeft = 0;
  }

  onState(from: BrainState, to: BrainState): void {
    this.ai.emit({ type: 'state', npc: this.id, from, to, time: this.now });
    if (from === 'idle' && to === 'alert') this.fireOutput('OnAlert', this.sp.player);
  }

  // ─── Weapon ─────────────────────────────────────────────────────────────────────────────────

  private updateWeapon(): void {
    if (this.reloadingUntil > 0 && this.now >= this.reloadingUntil) {
      this.reloadingUntil = 0;
      this.clip = this.profile.weapon.clip;
    }
    if (this.now < this.flinchUntil) {
      this.burstLeft = 0;
      return;
    }
    this.combatThink();
  }

  /** Default weapon behaviour: bursts at the player when the brain allows. Subclasses override. */
  protected combatThink(): void {
    const w = this.profile.weapon;
    const now = this.now;
    if (this.reloading) return;
    if (this.burstLeft > 0) {
      if (!this.brain.canShoot() || !this.clearShot()) {
        this.endBurst();
        return;
      }
      if (now >= this.nextRoundAt) this.fireRound();
      return;
    }
    if (this.clip <= 0) {
      this.startReload();
      return;
    }
    if (!this.brain.canShoot() || now < this.nextBurstAt) return;
    if (this.senses.dist > w.range || this.aimError() > AIM_TOLERANCE || !this.clearShot()) return;
    const n = Math.min(w.burst, this.clip);
    if (!this.squad.requestShot(this.id, now, n * w.burstInterval)) return;
    this.burstLeft = n;
    this.nextRoundAt = now;
  }

  protected endBurst(): void {
    this.burstLeft = 0;
    this.nextBurstAt = this.now + this.profile.weapon.burstCooldown;
    this.brain.noteBurst();
  }

  /** No wall (or squadmate) between the muzzle and the player. */
  clearShot(): boolean {
    this.muzzlePosition(muzzleTmp);
    this.sp.collision.traceLine(
      muzzleTmp,
      this.senses.target,
      MASK_SHOT,
      (id) => id !== this.id,
      trace,
    );
    return trace.fraction >= 1 && !trace.startSolid;
  }

  /** Spread half-angle (degrees) a shot at `dist` would have right now. */
  currentSpread(dist: number): number {
    const w = this.profile.weapon;
    let ramp = 1;
    if (this.sightSince >= 0 && w.rampTime > 0) {
      const k = Math.min(1, Math.max(0, (this.now - this.sightSince) / w.rampTime));
      ramp = w.rampStart + (1 - w.rampStart) * k;
    } else if (this.sightSince < 0) ramp = w.rampStart;
    return (
      (w.baseSpread + (w.spreadPer1000 * dist) / 1000) * (this.isMoving ? w.moveSpread : 1) * ramp
    );
  }

  private fireRound(): void {
    const w = this.profile.weapon;
    this.burstLeft--;
    this.clip--;
    this.nextRoundAt = this.now + w.burstInterval;
    this.shootAt(this.senses.target, w.damage);
    if (this.burstLeft <= 0 || this.clip <= 0) this.endBurst();
  }

  /**
   * Fires one round toward `target` with the current spread. The player is not a box in the
   * collision world, so the ray is tested against the player's hull and the hit is only counted
   * when nothing else (a wall, a squadmate) is nearer. Returns whether the player was hit.
   */
  protected shootAt(target: Vec3, damage: number, spreadDeg?: number): boolean {
    const w = this.profile.weapon;
    const sim = harmonicSim(this.sp);
    this.muzzlePosition(muzzleTmp);
    const m = muzzleTmp;
    const dist = distance(m, target);
    const dx = target.x - m.x;
    const dy = target.y - m.y;
    const dz = target.z - m.z;
    const len = Math.hypot(dx, dy, dz) || 1;
    dirTmp.x = dx / len;
    dirTmp.y = dy / len;
    dirTmp.z = dz / len;
    const spread = spreadDeg ?? this.currentSpread(dist);
    const off = spreadOffset(this.id * 8191 + this.shotCount++, spread);
    // Basis perpendicular to the aim.
    let rx = dirTmp.y;
    let ry = -dirTmp.x;
    const rl = Math.hypot(rx, ry) || 1;
    rx /= rl;
    ry /= rl;
    const ux = ry * dirTmp.z;
    const uy = -rx * dirTmp.z;
    const uz = rx * dirTmp.y - ry * dirTmp.x;
    const d: Vec3 = {
      x: dirTmp.x + rx * off.x + ux * off.y,
      y: dirTmp.y + ry * off.x + uy * off.y,
      z: dirTmp.z + uz * off.y,
    };
    normalize(d);
    const p = this.sp.player;
    const bmin = vec3(p.origin.x + p.mins.x, p.origin.y + p.mins.y, p.origin.z + p.mins.z);
    const bmax = vec3(p.origin.x + p.maxs.x, p.origin.y + p.maxs.y, p.origin.z + p.maxs.z);
    let tp = p.dead ? null : rayBoxDistance(m, d, bmin, bmax);
    if (tp !== null && tp > w.range) tp = null;
    let hitPlayer = false;
    const from = copy(vec3(), m);
    if (sim) {
      const hit = sim.combat.hitscan(from, d, tp ?? w.range, damage, this);
      if (tp !== null && hit.kind === 'none') {
        sim.combat.applyDamage(p, {
          amount: damage,
          type: 'bullet',
          attacker: this,
          position: vec3(from.x + d.x * tp, from.y + d.y * tp, from.z + d.z * tp),
          direction: d,
        });
        hitPlayer = true;
      }
    }
    harmonicSounds.sfx(w.sound, { pos: from, entity: this.id, rate: w.soundRate });
    this.playAnim('fire', false, true);
    this.fireAnimUntil = this.now + 0.3;
    this.ai.emit({ type: 'shot', npc: this.id, time: this.now, hitPlayer, spread });
    return hitPlayer;
  }

  // ─── Damage / death ─────────────────────────────────────────────────────────────────────────

  /** Subclasses scale the damage (the shield). */
  protected modifyDamage(info: DamageInfo): number {
    return info.damage;
  }

  override onTakeDamage(info: DamageInfo): number {
    if (this.dead || this.takeDamage !== DAMAGE_YES) return 0;
    const dmg = this.modifyDamage(info);
    if (dmg <= 0) return 0;
    const dealt = Math.min(dmg, Math.max(this.health, 0));
    this.health -= dmg;
    const attacker = this.sp.entity(info.attacker);
    this.fireOutput('OnHurt', attacker);
    this.brain.hurt(dmg, attacker ? attacker.origin : this.sp.player.origin);
    if (this.health <= 0) {
      this.die(attacker);
    } else if (dmg >= FLINCH_MIN_DAMAGE && this.now >= this.nextFlinchAt) {
      this.flinchUntil = this.now + FLINCH_TIME;
      this.nextFlinchAt = this.now + FLINCH_COOLDOWN;
      this.burstLeft = 0;
      this.stopMoving();
    }
    return dealt;
  }

  die(attacker: Entity | null): void {
    if (this.dead) return;
    this.dead = true;
    this.health = 0;
    this.stopMoving();
    this.burstLeft = 0;
    this.squad.leave(this);
    this.sp.collision.removeBox(this);
    this.onDeath();
    this.playAnim('die', false, true);
    this.ai.emit({ type: 'death', npc: this.id, time: this.now });
    this.fireOutput('OnDeath', attacker);
    this.takeDamage = DAMAGE_NO;
  }

  protected onDeath(): void {}

  override onRemove(): void {
    this.sp.collision.removeBox(this);
    this.squadRef?.leave(this);
    this.ai.npcs.delete(this);
  }

  override acceptInput(
    input: string,
    value: string,
    activator: Entity | null,
    caller: Entity | null,
  ): boolean {
    switch (input.toLowerCase()) {
      case 'wake':
        this.brain.wake();
        return true;
      case 'sleep':
        this.brain.asleep = true;
        return true;
      case 'setenemy':
        this.brain.forceEngage(this.sp.player.origin);
        return true;
      case 'kill':
        this.die(activator);
        return true;
      default:
        return super.acceptInput(input, value, activator, caller);
    }
  }

  // ─── Animation ──────────────────────────────────────────────────────────────────────────────

  protected playAnim(name: string, loop: boolean, restart = false): void {
    if (!restart && this.anim?.sequence === name) return;
    this.playSequence(name, 1, loop);
  }

  private updateAnim(): void {
    const now = this.now;
    if (this.dead) return;
    if (now < this.flinchUntil) return this.playAnim('hurt', false);
    if (this.reloading) return this.playAnim('reload', false);
    if (now < this.fireAnimUntil) return;
    if (this.isMoving) return this.playAnim(this.moveRun ? 'run' : 'walk', true);
    const s = this.brain.state;
    if (s === 'alert' || s === 'engage' || s === 'cover' || s === 'search')
      return this.playAnim('aim', true);
    this.playAnim('idle', true);
  }
}
