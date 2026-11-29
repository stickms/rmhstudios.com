/**
 * The Meridian Recovery contractors (plan H2.2): `npc_meridian_trooper` (coil-rifle bursts,
 * covers when hurt), `npc_meridian_shield` (a slow advance behind a shield: bullets from the front
 * mostly bounce, melee and rear hits do full damage) and `npc_meridian_sniper` (holds a perch,
 * paints a visible laser for `SNIPER_TELEGRAPH_TIME`, then fires at where the laser locked).
 * All numbers: `constants.ts`.
 */
import { DMG_CLUB, type DamageInfo } from '../../../tf2-game/sim/damage';
import { copy, distance, vec3, type Vec3 } from '../../../tf2-game/core/vec';
import { registerSp, SpEntity } from '../../../sp-game/entities/base';
import { harmonicSim } from '../index';
import {
  AIM_TOLERANCE,
  SHIELD,
  SHIELD_ARC,
  SHIELD_BASH_COOLDOWN,
  SHIELD_BASH_DAMAGE,
  SHIELD_BASH_RANGE,
  SHIELD_BASH_WINDUP,
  SHIELD_FRONT_PASS,
  SNIPER,
  SNIPER_ABORT_BLOCKED,
  SNIPER_BEAM_MAX_SEGMENTS,
  SNIPER_BEAM_MODEL,
  SNIPER_BEAM_SEGMENT,
  SNIPER_LOCK_TIME,
  SNIPER_TELEGRAPH_TIME,
  TROOPER,
  type EnemyProfile,
} from './constants';
import { HarmonicNpc } from './npc';

const DEG = 180 / Math.PI;

export class MeridianTrooper extends HarmonicNpc {
  readonly profile: EnemyProfile = TROOPER;
}

/** Whether a hit travelling along `info.force` (or from the attacker) lands on the shield side. */
export function hitIsFrontal(
  facingYaw: number,
  origin: Vec3,
  info: DamageInfo,
  attacker: Vec3 | null,
): boolean {
  let hx = -info.force.x;
  let hy = -info.force.y;
  if (Math.hypot(hx, hy) < 1e-6 && attacker) {
    hx = attacker.x - origin.x;
    hy = attacker.y - origin.y;
  }
  const l = Math.hypot(hx, hy);
  if (l < 1e-6) return false;
  const yaw = facingYaw / DEG;
  return (hx * Math.cos(yaw) + hy * Math.sin(yaw)) / l >= Math.cos(SHIELD_ARC / DEG);
}

export class MeridianShield extends HarmonicNpc {
  readonly profile: EnemyProfile = SHIELD;
  private bashStart = -1;
  private nextBashAt = 0;

  protected override modifyDamage(info: DamageInfo): number {
    if (info.damageType & DMG_CLUB) return info.damage;
    const a = this.sp.entity(info.attacker);
    return hitIsFrontal(this.angles.y, this.origin, info, a ? a.origin : null)
      ? info.damage * SHIELD_FRONT_PASS
      : info.damage;
  }

  protected override combatThink(): void {
    const now = this.now;
    const near = this.senses.sees && this.senses.dist <= SHIELD_BASH_RANGE;
    if (this.bashStart >= 0) {
      if (now - this.bashStart >= SHIELD_BASH_WINDUP) {
        this.bashStart = -1;
        this.nextBashAt = now + SHIELD_BASH_COOLDOWN;
        const sim = harmonicSim(this.sp);
        if (sim && this.senses.dist <= SHIELD_BASH_RANGE * 1.3)
          sim.combat.applyDamage(this.sp.player, {
            amount: SHIELD_BASH_DAMAGE,
            type: 'melee',
            attacker: this,
            position: this.senses.target,
            direction: vec3(Math.cos(this.angles.y / DEG), Math.sin(this.angles.y / DEG), 0),
          });
      }
      return;
    }
    if (near && this.brain.state === 'engage' && now >= this.nextBashAt) {
      this.bashStart = now;
      this.burstLeft = 0;
      this.playAnim('fire', false, true);
      this.fireAnimUntil = now + SHIELD_BASH_WINDUP;
      return;
    }
    super.combatThink();
  }
}

/** A thin glowing segment of the sniper's laser (the `laser_segment` model). */
export class HarmonicBeam extends SpEntity {
  override spawn(): void {
    super.spawn();
    this.model = SNIPER_BEAM_MODEL;
  }
}

export class MeridianSniper extends HarmonicNpc {
  readonly profile: EnemyProfile = SNIPER;
  private start = -1;
  private readonly aim = vec3();
  private blockedSince = -1;
  private readonly beam: HarmonicBeam[] = [];
  /** Whether a telegraph is under way (the laser is visible). */
  get telegraphing(): boolean {
    return this.start >= 0;
  }
  /** Where the laser is pointing. */
  get laserTarget(): Vec3 {
    return this.aim;
  }

  protected override combatThink(): void {
    const w = this.profile.weapon;
    const now = this.now;
    if (this.start >= 0) return this.telegraph();
    if (this.reloading) return;
    if (this.clip <= 0) {
      this.startReload();
      return;
    }
    if (!this.brain.canShoot() || now < this.nextBurstAt) return;
    if (this.senses.dist > w.range || this.aimError() > AIM_TOLERANCE || !this.clearShot()) return;
    if (!this.squad.requestShot(this.id, now, SNIPER_TELEGRAPH_TIME)) return;
    this.start = now;
    this.blockedSince = -1;
    copy(this.aim, this.senses.target);
    this.muzzlePosition(muzzle);
    this.ai.emit({
      type: 'telegraph',
      npc: this.id,
      time: now,
      from: copy(vec3(), muzzle),
      to: copy(vec3(), this.aim),
    });
    this.updateBeam();
  }

  private telegraph(): void {
    const now = this.now;
    const t = now - this.start;
    const visible = this.senses.sees && this.clearShot();
    if (visible) {
      this.blockedSince = -1;
      if (t < SNIPER_TELEGRAPH_TIME - SNIPER_LOCK_TIME) copy(this.aim, this.senses.target);
    } else if (this.blockedSince < 0) this.blockedSince = now;
    else if (now - this.blockedSince > SNIPER_ABORT_BLOCKED) {
      this.abort();
      return;
    }
    this.updateBeam();
    if (t >= SNIPER_TELEGRAPH_TIME) {
      const w = this.profile.weapon;
      this.clip--;
      const hit = this.shootAt(this.aim, w.damage, w.baseSpread);
      this.ai.emit({ type: 'sniper', npc: this.id, time: now, hitPlayer: hit });
      this.finish(w.burstCooldown);
      this.brain.noteBurst();
    }
  }

  private abort(): void {
    this.finish(1);
  }

  private finish(cooldown: number): void {
    this.start = -1;
    this.nextBurstAt = this.now + cooldown;
    this.squad.releaseShot(this.id);
    this.clearBeam();
  }

  private updateBeam(): void {
    this.muzzlePosition(muzzle);
    const dx = this.aim.x - muzzle.x;
    const dy = this.aim.y - muzzle.y;
    const dz = this.aim.z - muzzle.z;
    const len = Math.hypot(dx, dy, dz) || 1;
    const n = Math.min(SNIPER_BEAM_MAX_SEGMENTS, Math.ceil(len / SNIPER_BEAM_SEGMENT));
    const yaw = Math.atan2(dy, dx) * DEG;
    const pitch = -Math.asin(dz / len) * DEG;
    while (this.beam.length < n)
      this.beam.push(this.sp.spawnEntity('harmonic_beam') as HarmonicBeam);
    while (this.beam.length > n) this.sp.remove(this.beam.pop()!);
    for (let i = 0; i < n; i++) {
      const b = this.beam[i];
      const s = i * SNIPER_BEAM_SEGMENT;
      b.origin.x = muzzle.x + (dx / len) * s;
      b.origin.y = muzzle.y + (dy / len) * s;
      b.origin.z = muzzle.z + (dz / len) * s;
      b.angles.x = pitch;
      b.angles.y = yaw;
    }
  }

  private clearBeam(): void {
    for (const b of this.beam) this.sp.remove(b);
    this.beam.length = 0;
  }

  protected override onDeath(): void {
    this.start = -1;
    this.clearBeam();
  }

  /** Distance from the laser's source to its target (for tests). */
  laserLength(): number {
    this.muzzlePosition(muzzle);
    return distance(muzzle, this.aim);
  }
}

const muzzle = vec3();

registerSp(MeridianTrooper, 'npc_meridian_trooper');
registerSp(MeridianShield, 'npc_meridian_shield');
registerSp(MeridianSniper, 'npc_meridian_sniper');
registerSp(HarmonicBeam, 'harmonic_beam');
