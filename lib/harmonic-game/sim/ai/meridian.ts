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
  LAMP_BEAM_AFTER,
  LAMP_BEAM_MODEL,
  LAMP_FIRST_DELAY,
  LAMP_HEIGHT,
  LAMP_MAX_PULLS,
  LAMP_PERIOD,
  LAMP_RANGE,
  LAMP_TARGET_HEIGHT,
  LAMP_TELEGRAPH,
  TROOPER,
  TUNED,
  VOSS,
  VOSS_ARMOUR,
  VOSS_SURRENDER_FRACTION,
  type EnemyProfile,
} from './constants';
import { mapBlocks } from './cover';
import { HarmonicNpc } from './npc';
import { UnstrungEcho, UnstrungNpc } from './unstrung';
import { harmonicSounds } from '../../audio/events';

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

/** One segment of a tuned trooper's lamp beam (the `lamp_beam` model: cold, not the sniper's red). */
export class HarmonicLampBeam extends HarmonicBeam {
  override spawn(): void {
    super.spawn();
    this.model = LAMP_BEAM_MODEL;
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

/**
 * Lays a straight run of `harmonic_beam` segments from `from` to `to`, reusing and trimming `pool`
 * (the sniper's laser does the same by hand).
 */
function drawBeam(sp: HarmonicNpc['sp'], pool: HarmonicBeam[], from: Vec3, to: Vec3): void {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const dz = to.z - from.z;
  const len = Math.hypot(dx, dy, dz) || 1;
  const n = Math.min(SNIPER_BEAM_MAX_SEGMENTS, Math.ceil(len / SNIPER_BEAM_SEGMENT));
  const yaw = Math.atan2(dy, dx) * DEG;
  const pitch = -Math.asin(dz / len) * DEG;
  while (pool.length < n) pool.push(sp.spawnEntity('harmonic_lamp_beam') as HarmonicBeam);
  while (pool.length > n) sp.remove(pool.pop()!);
  for (let i = 0; i < n; i++) {
    const b = pool[i];
    const s = i * SNIPER_BEAM_SEGMENT;
    b.origin.x = from.x + (dx / len) * s;
    b.origin.y = from.y + (dy / len) * s;
    b.origin.z = from.z + (dz / len) * s;
    b.angles.x = pitch;
    b.angles.y = yaw;
  }
}

/**
 * `npc_meridian_tuned` (plan H4.6): a trooper whose phase lamp drags the Unstrung into the present.
 * Once alerted it picks, every `LAMP_PERIOD` seconds, up to `LAMP_MAX_PULLS` out-of-layer Unstrung
 * within `LAMP_RANGE` and in line of sight of the lamp, paints a beam on the first for
 * `LAMP_TELEGRAPH` seconds (the warning), then pulls them all into the player's layer with a free
 * `tuner.pull` (they stay `UNSTRUNG_PULL_HOLD` seconds). Input `LampOff` (Sana's act) darkens the
 * lamp for good, `LampOn` relights it. Output `OnPull` fires once per pull. Otherwise a trooper.
 */
export class MeridianTuned extends HarmonicNpc {
  readonly profile: EnemyProfile = TUNED;
  /** Whether the lamp is lit. */
  lit = true;
  /** Pulls made so far (people dragged over, not volleys). */
  pulled = 0;
  private nextLampAt = -1;
  private lampStart = -1;
  private beamUntil = -1;
  private targets: UnstrungNpc[] = [];
  private readonly beam: HarmonicBeam[] = [];

  /** Whether the beam is painted on a target (the telegraph). */
  get telegraphing(): boolean {
    return this.lampStart >= 0;
  }

  /** The lamp's position (the shoulder). */
  lampPosition(out: Vec3): Vec3 {
    out.x = this.origin.x;
    out.y = this.origin.y;
    out.z = this.origin.z + LAMP_HEIGHT;
    return out;
  }

  override simulate(): void {
    super.simulate();
    if (!this.dead) this.lampThink();
  }

  private lampThink(): void {
    const now = this.now;
    const active = this.lit && !this.brain.asleep && this.brain.state !== 'idle';
    if (!active) {
      this.cancelLamp();
      this.nextLampAt = -1;
      return;
    }
    if (this.nextLampAt < 0) this.nextLampAt = now + LAMP_FIRST_DELAY;
    if (this.lampStart >= 0) {
      const lead = this.targets[0];
      if (!lead || lead.dead || lead.removed || lead.inPlayerLayer()) {
        this.cancelLamp();
        this.nextLampAt = now + 1;
        return;
      }
      this.paint(lead);
      if (now - this.lampStart >= LAMP_TELEGRAPH) this.pull();
      return;
    }
    if (this.beamUntil >= 0 && now >= this.beamUntil) this.clearBeam();
    if (now < this.nextLampAt) return;
    this.targets = this.pickTargets();
    if (this.targets.length === 0) {
      this.nextLampAt = now + 1;
      return;
    }
    this.lampStart = now;
    this.clearBeam();
    harmonicSounds.sfx('tuner.listen_on', { pos: this.origin, entity: this.id });
    this.paint(this.targets[0]);
  }

  private pickTargets(): UnstrungNpc[] {
    const here = this.lampPosition(lampFrom);
    const player = this.sp.player.origin;
    const found: Array<{ npc: UnstrungNpc; key: number }> = [];
    for (const n of this.ai.npcs) {
      if (!(n instanceof UnstrungNpc) || n instanceof UnstrungEcho) continue;
      if (n.dead || n.removed || n.inPlayerLayer()) continue;
      if (distance(n.origin, here) > LAMP_RANGE) continue;
      lampTo.x = n.origin.x;
      lampTo.y = n.origin.y;
      lampTo.z = n.origin.z + LAMP_TARGET_HEIGHT;
      if (mapBlocks(this.sp, here, lampTo)) continue;
      found.push({ npc: n, key: distance(n.origin, player) });
    }
    found.sort((a, b) => a.key - b.key || a.npc.id - b.npc.id);
    return found.slice(0, LAMP_MAX_PULLS).map((f) => f.npc);
  }

  private paint(target: UnstrungNpc): void {
    lampTo.x = target.origin.x;
    lampTo.y = target.origin.y;
    lampTo.z = target.origin.z + LAMP_TARGET_HEIGHT;
    drawBeam(this.sp, this.beam, this.lampPosition(lampFrom), lampTo);
  }

  private pull(): void {
    const sim = harmonicSim(this.sp);
    const done: number[] = [];
    for (const t of this.targets) {
      if (t.dead || t.removed || t.inPlayerLayer()) continue;
      if (sim?.tuner.pull(t, { free: true }).ok) {
        done.push(t.id);
        this.pulled++;
      }
    }
    this.targets = [];
    this.lampStart = -1;
    this.beamUntil = this.now + LAMP_BEAM_AFTER;
    this.nextLampAt = this.now + LAMP_PERIOD;
    this.ai.emit({ type: 'lamp', npc: this.id, time: this.now, pulled: done });
    if (done.length > 0) this.fireOutput('OnPull', this.sp.player);
  }

  private cancelLamp(): void {
    this.lampStart = -1;
    this.beamUntil = -1;
    this.targets = [];
    this.clearBeam();
  }

  private clearBeam(): void {
    for (const b of this.beam) this.sp.remove(b);
    this.beam.length = 0;
    this.beamUntil = -1;
  }

  protected override onDeath(): void {
    this.cancelLamp();
  }

  override acceptInput(
    input: string,
    value: string,
    activator: Parameters<HarmonicNpc['acceptInput']>[2],
    caller: Parameters<HarmonicNpc['acceptInput']>[3],
  ): boolean {
    switch (input.toLowerCase()) {
      case 'lampoff':
        this.lit = false;
        this.cancelLamp();
        return true;
      case 'lampon':
        this.lit = true;
        return true;
      default:
        return super.acceptInput(input, value, activator, caller);
    }
  }
}

/**
 * `npc_meridian_voss` (plan H4.6): Commander Teo Voss. A pistol, 160 health, an armour plate. He
 * cannot be killed while standing: a hit that would take him to `VOSS_SURRENDER_FRACTION` of his
 * health stops there and he surrenders (fires `OnSurrender`, stops fighting, stands unarmed). Once
 * surrendered, any damage from anything but another NPC kills him (`OnDeath`): that is the
 * player's choice. `Kill` before the surrender makes him surrender instead.
 */
export class MeridianVoss extends HarmonicNpc {
  readonly profile: EnemyProfile = VOSS;
  surrendered = false;
  private pending = false;

  private get floor(): number {
    return this.maxHealth * VOSS_SURRENDER_FRACTION;
  }

  protected override modifyDamage(info: DamageInfo): number {
    const fromNpc = this.sp.entity(info.attacker) instanceof HarmonicNpc;
    if (this.surrendered) return fromNpc ? 0 : Math.max(info.damage, this.health);
    const d = info.damage * (1 - VOSS_ARMOUR);
    const room = this.health - this.floor;
    if (d < room) return d;
    this.pending = true;
    return Math.max(room, 0);
  }

  override simulate(): void {
    if (this.pending && !this.surrendered && !this.dead) this.surrender();
    super.simulate();
  }

  protected override combatThink(): void {
    if (this.surrendered) return;
    super.combatThink();
  }

  private surrender(): void {
    this.surrendered = true;
    this.pending = false;
    this.health = Math.min(this.health, this.floor);
    this.brain.asleep = true;
    this.brain.state = 'idle';
    this.stopMoving();
    this.burstLeft = 0;
    this.squad.releaseShot(this.id);
    this.releaseCover();
    this.ai.emit({ type: 'surrender', npc: this.id, time: this.now });
    this.fireOutput('OnSurrender', this.sp.player);
  }

  override acceptInput(
    input: string,
    value: string,
    activator: Parameters<HarmonicNpc['acceptInput']>[2],
    caller: Parameters<HarmonicNpc['acceptInput']>[3],
  ): boolean {
    if (input.toLowerCase() === 'kill' && !this.surrendered && !this.dead) {
      this.surrender();
      return true;
    }
    if (input.toLowerCase() === 'surrender' && !this.dead) {
      if (!this.surrendered) this.surrender();
      return true;
    }
    return super.acceptInput(input, value, activator, caller);
  }
}

const lampFrom = vec3();
const lampTo = vec3();
const muzzle = vec3();

registerSp(MeridianTrooper, 'npc_meridian_trooper');
registerSp(MeridianShield, 'npc_meridian_shield');
registerSp(MeridianSniper, 'npc_meridian_sniper');
registerSp(HarmonicBeam, 'harmonic_beam');
registerSp(HarmonicLampBeam, 'harmonic_lamp_beam');
registerSp(MeridianTuned, 'npc_meridian_tuned');
registerSp(MeridianVoss, 'npc_meridian_voss');
