/**
 * The Unstrung (plan H2.3; story.md): the rest of the 1971 crew, smeared across the string. Not
 * monsters — people out of phase, hostile because every touch of the present hurts them. Each one
 * lives in a phase layer and FLICKERS between the two on a seeded schedule; it can only be hurt
 * (and can only hurt) while it is in the player's layer.
 *
 *   npc_unstrung_drifter   slow, persistent, grabs (damage + slows the player)
 *   npc_unstrung_stutter   blinks forward along the nav graph in skips, with a pause after each:
 *                          the pause is the window to hit it, the blur before the next skip is not
 *   npc_unstrung_chorus    several echoes of one person; only the REAL one takes damage and only
 *                          it is revealed while the player listens; killing it dissolves the
 *                          echoes (`npc_unstrung_echo`, spawned by the chorus; half damage)
 *
 * Keys (on top of `HarmonicNpc`'s): `layer` (past|present: the layer it starts in; default
 * past), `steady` (1: never flickers), chorus `count` (people, the real one included). Outputs: `OnAlert`, `OnHurt`, `OnDeath`.
 * Inputs: `Wake`, `Sleep`, `SetEnemy`, `Kill`.
 *
 * Presentation is all in the sim: `renderMode`/`renderAlpha` give the faded body, the telegraph
 * (a strobing fade before every layer change), the cold ghost while the Tuner listens (alpha 0
 * otherwise, which the renderer hides) and the fade-out of death ("resolving": no gore). An
 * out-of-layer body also leaves the collision world, so shots pass through it.
 *
 * A Tuner `pull` (the phase service's `entityShifted` that this entity did not cause) holds it in
 * the player's layer for `UNSTRUNG_PULL_HOLD` seconds. The grab's slow is `SpPlayer.speedScale`.
 * Deterministic: seeded by the entity id, timed by `world.curtime`. All numbers: `constants.ts`.
 */
import { copy, vec3, type Vec3 } from '../../../tf2-game/core/vec';
import { DAMAGE_NO } from '../../../tf2-game/sim/entity';
import { registerSp } from '../../../sp-game/entities/base';
import { hash01 } from '../../assets/rng';
import { harmonicSounds } from '../../audio/events';
import type { HarmonicDamage } from '../combat';
import { harmonicSim } from '../index';
import { attachPhase, getPhase, otherLayer, type PhaseLayer, type PhaseService } from '../phase';
import {
  CHORUS,
  CHORUS_COUNT,
  CHORUS_ECHO_LISTEN_ALPHA,
  CHORUS_GRAB,
  CHORUS_SPREAD,
  DRIFTER,
  DRIFTER_GRAB,
  ECHO_DAMAGE_SCALE,
  ECHO_HIT_COOLDOWN,
  ECHO_SLOW_SCALE,
  FLICKER_ENTER_CLEARANCE,
  FLICKER_IN_DWELL,
  FLICKER_OUT_DWELL,
  FLICKER_RETRY,
  FLICKER_STROBE_HZ,
  FLICKER_TELEGRAPH,
  GRAB_FORGIVENESS,
  GRAB_REACH_Z,
  RELENTLESS_REFRESH,
  RESOLVE_TIME,
  STUTTER,
  STUTTER_GRAB,
  STUTTER_PAUSE,
  STUTTER_PAUSE_JITTER,
  STUTTER_SKIP_DISTANCE,
  STUTTER_STOP_RANGE,
  STUTTER_WINDUP,
  UNSTRUNG_ALPHA,
  UNSTRUNG_ALPHA_LOW,
  UNSTRUNG_GHOST_ALPHA,
  UNSTRUNG_HOME_LAYER,
  UNSTRUNG_PULL_HOLD,
  UNSTRUNG_SEED,
  VOICE_INTERVAL,
  VOICE_RATE,
  VOICE_VOLUME,
  type EnemyProfile,
  type GrabDef,
} from './constants';
import type { BrainState } from './brain';
import { HarmonicNpc } from './npc';
import { stepMove } from './nav';

const RENDER_TRANS_ALPHA = 4;
const TAU = Math.PI * 2;

const goalTmp = vec3();

/**
 * Seconds an Unstrung spends in its next dwell: in the player's layer (`inLayer`) or out of it.
 * Pure: the same (id, index, state) always gives the same number.
 */
export function flickerDwell(id: number, index: number, inLayer: boolean): number {
  const [lo, hi] = inLayer ? FLICKER_IN_DWELL : FLICKER_OUT_DWELL;
  return lo + hash01(UNSTRUNG_SEED, id, index, inLayer ? 1 : 0) * (hi - lo);
}

const lerp = (a: number, b: number, k: number): number => a + (b - a) * k;

export abstract class UnstrungNpc extends HarmonicNpc {
  abstract override readonly profile: EnemyProfile;
  /** The melee this person has. */
  abstract readonly grab: GrabDef;
  /** Keeps hunting after losing sight (every Unstrung but the mourners the story adds later). */
  protected relentless = true;

  // Layer flicker.
  private phaseSvc: PhaseService | null = null;
  private layerReady = false;
  private unsubscribe: (() => void) | null = null;
  private selfShift = false;
  /** World time of the next layer change (`NaN` until the first tick). */
  nextFlipAt = Number.NaN;
  /** Layer changes made so far (the schedule's counter). */
  flipIndex = 0;
  /** Whether the body is currently in the player's layer (solid, hittable, hostile). */
  present = true;

  // Grab.
  protected grabStart = -1;
  private nextGrabAt = 0;

  // Voice / persistence.
  protected hunting = false;
  private nextVoiceAt = 0;
  private nextRefreshAt = 0;

  // Death.
  protected deadAt = -1;
  private resolveAlpha = 0;

  protected get phaseService(): PhaseService {
    return (this.phaseSvc ??= getPhase(this.sp) ?? attachPhase(this.sp));
  }

  /** The Unstrung whose schedule this one follows (itself, except for chorus echoes). */
  protected leader(): UnstrungNpc {
    return this;
  }

  protected get damageScale(): number {
    return 1;
  }

  protected get isEcho(): boolean {
    return false;
  }

  /** True while the body is smeared and cannot be hurt (the Stutter's blur before a skip). */
  get smeared(): boolean {
    return false;
  }

  /** Whether the body is in the player's layer right now. */
  inPlayerLayer(): boolean {
    return this.phaseService.isInPlayerLayer(this);
  }

  /** Whether the layer change is within its telegraph (0..1), or -1. */
  protected telegraphProgress(): number {
    const at = this.leader().nextFlipAt;
    if (Number.isNaN(at)) return -1;
    const t = this.now - (at - FLICKER_TELEGRAPH);
    return t < 0 ? -1 : Math.min(1, t / FLICKER_TELEGRAPH);
  }

  override isSolid(): boolean {
    return this.present && super.isSolid();
  }

  // ─── The tick ───────────────────────────────────────────────────────────────────────────────

  override simulate(): void {
    if (this.dead) {
      super.simulate();
      this.drawResolve();
      return;
    }
    this.layerTick();
    this.keepHunting();
    this.unstrungThink();
    super.simulate();
    this.voiceTick();
    this.draw();
  }

  /** Subclass per-tick behaviour that runs before the base tick (the Stutter's skips). */
  protected unstrungThink(): void {}

  // ─── Layer flicker ──────────────────────────────────────────────────────────────────────────

  private initLayer(): void {
    const ph = this.phaseService;
    if (ph.getLayer(this) === 'both') {
      const l = this.leader() === this ? this.homeLayer() : ph.getLayer(this.leader());
      this.setLayerQuiet(l === 'both' ? UNSTRUNG_HOME_LAYER : l);
    }
    this.unsubscribe = ph.on('entityShifted', (e) => {
      if (e.entity !== this || this.selfShift || this.leader() !== this) return;
      // A Tuner pull: the player's layer, held for a while.
      if (e.to === ph.currentLayer) {
        this.flipIndex++;
        this.nextFlipAt = this.now + UNSTRUNG_PULL_HOLD;
      }
    });
    if (this.leader() === this)
      this.nextFlipAt = this.steady
        ? Infinity
        : this.now + flickerDwell(this.id, 0, ph.isInPlayerLayer(this));
    this.layerReady = true;
  }

  protected homeLayer(): PhaseLayer {
    const l = this.kvString('layer').trim().toLowerCase();
    return l === 'present' ? 'present' : l === 'past' ? 'past' : UNSTRUNG_HOME_LAYER;
  }

  private setLayerQuiet(layer: PhaseLayer): void {
    this.selfShift = true;
    this.phaseService.setEntityLayer(this, layer);
    this.selfShift = false;
  }

  private layerTick(): void {
    if (!this.layerReady) this.initLayer();
    const ph = this.phaseService;
    const lead = this.leader();
    const now = this.now;
    if (lead !== this) {
      // An echo wears its person's layer.
      const want = ph.getLayer(lead);
      if (want !== 'both' && ph.getLayer(this) !== want) this.setLayerQuiet(want);
    } else if (now >= this.nextFlipAt) this.flip();
    this.setPresent(ph.isInPlayerLayer(this));
  }

  /** Key `steady 1`: never flickers (scripted encounters, screenshots). */
  private get steady(): boolean {
    return this.kvBool('steady');
  }

  private flip(): void {
    if (this.steady) {
      this.nextFlipAt = Infinity;
      return;
    }
    const ph = this.phaseService;
    const cur = ph.getLayer(this);
    const from: PhaseLayer = cur === 'both' ? ph.currentLayer : cur;
    const to = otherLayer(from);
    if (to === ph.currentLayer && this.playerNear(FLICKER_ENTER_CLEARANCE)) {
      this.nextFlipAt = this.now + FLICKER_RETRY;
      return;
    }
    this.setLayerQuiet(to);
    this.flipIndex++;
    this.nextFlipAt = this.now + flickerDwell(this.id, this.flipIndex, ph.isInPlayerLayer(this));
  }

  protected playerNear(r: number): boolean {
    const p = this.sp.player;
    return !p.dead && Math.hypot(p.origin.x - this.origin.x, p.origin.y - this.origin.y) < r;
  }

  /** Enters or leaves the collision world with the player's layer. */
  private setPresent(on: boolean): void {
    if (on === this.present) return;
    this.present = on;
    if (on) this.sp.collision.addBox(this);
    else {
      this.sp.collision.removeBox(this);
      this.grabStart = -1;
    }
  }

  // ─── Damage ─────────────────────────────────────────────────────────────────────────────────

  /** The combat veto (H1.1): out-of-layer, smeared and dead bodies cannot be hurt. */
  acceptsDamage(_d: HarmonicDamage): boolean {
    void _d;
    return !this.dead && this.present && !this.smeared;
  }

  override onRemove(): void {
    this.unsubscribe?.();
    this.unsubscribe = null;
    super.onRemove();
  }

  // ─── Grab ───────────────────────────────────────────────────────────────────────────────────

  /** The player is within `factor` times the grab's reach. */
  protected inReach(factor: number): boolean {
    const p = this.sp.player;
    return (
      Math.hypot(p.origin.x - this.origin.x, p.origin.y - this.origin.y) <=
        this.grab.range * factor && Math.abs(p.origin.z - this.origin.z) <= GRAB_REACH_Z
    );
  }

  protected override combatThink(): void {
    const g = this.grab;
    const now = this.now;
    if (this.grabStart >= 0) {
      if (!this.present || this.smeared) this.grabStart = -1;
      else if (now - this.grabStart >= g.windup) {
        this.grabStart = -1;
        this.nextGrabAt = now + g.cooldown;
        this.grabTouch();
      }
      return;
    }
    if (!this.present || this.smeared || now < this.nextGrabAt) return;
    if (this.senses.playerDead || !this.senses.sees || this.brain.state === 'idle') return;
    if (!this.inReach(1)) return;
    this.grabStart = now;
    this.playAnim('fire', false, true);
    this.fireAnimUntil = now + g.windup;
  }

  /** The touch: damage through combat, then the slow. */
  private grabTouch(): void {
    if (!this.inReach(GRAB_FORGIVENESS)) return;
    const sim = harmonicSim(this.sp);
    const p = this.sp.player;
    if (!sim || p.dead) return;
    const g = this.grab;
    const yaw = this.yawTo(p.origin) / (180 / Math.PI);
    sim.combat.applyDamage(p, {
      amount: g.damage * this.damageScale,
      type: 'melee',
      attacker: this,
      position: this.senses.target,
      direction: vec3(Math.cos(yaw), Math.sin(yaw), 0),
    });
    const time = g.slowTime * (this.isEcho ? ECHO_SLOW_SCALE : 1);
    if (g.slowScale < 1 && time > 0) {
      const now = this.now;
      const active = p.speedScaleUntil > now;
      p.speedScale = active ? Math.min(p.speedScale, g.slowScale) : g.slowScale;
      p.speedScaleUntil = Math.max(active ? p.speedScaleUntil : 0, now + time);
    }
    harmonicSounds.sfx('unstrung.voice', {
      entity: this.id,
      rate: VOICE_RATE * 0.75,
      volume: VOICE_VOLUME,
    });
  }

  // ─── Hunting, voice ─────────────────────────────────────────────────────────────────────────

  /** A relentless hunter keeps being told where the player is, so it never gives up. */
  private keepHunting(): void {
    if (!this.relentless || !this.hunting || this.brain.asleep || this.senses.playerDead) return;
    if (this.now < this.nextRefreshAt) return;
    const s = this.brain.state;
    if (s === 'search' || s === 'return' || s === 'idle') {
      this.nextRefreshAt = this.now + RELENTLESS_REFRESH;
      this.brain.forceEngage(this.sp.player.origin);
    }
  }

  override onState(from: BrainState, to: BrainState): void {
    super.onState(from, to);
    if (to === 'alert') {
      this.hunting = true;
      if (from === 'idle') {
        this.voice(VOICE_RATE, VOICE_VOLUME);
        this.nextVoiceAt = this.now + this.voiceGap();
      }
    }
  }

  private voiceGap(): number {
    const [lo, hi] = VOICE_INTERVAL;
    return lo + hash01(UNSTRUNG_SEED, this.id, this.shotCount++, 99) * (hi - lo);
  }

  private voice(rate: number, volume: number): void {
    const jitter = 0.9 + hash01(UNSTRUNG_SEED, this.id, this.shotCount, 7) * 0.2;
    // Heard out of layer too, but dulled: you hear them before you can see them.
    harmonicSounds.sfx('unstrung.voice', {
      entity: this.id,
      rate: rate * jitter,
      volume: this.present ? volume : volume * 0.5,
    });
  }

  private voiceTick(): void {
    if (!this.hunting || this.brain.asleep || this.now < this.nextVoiceAt) return;
    this.nextVoiceAt = this.now + this.voiceGap();
    this.voice(VOICE_RATE * 0.9, VOICE_VOLUME * 0.6);
  }

  // ─── Presentation ───────────────────────────────────────────────────────────────────────────

  /** The alpha (0-255) this body is drawn with right now. */
  protected computeAlpha(): number {
    const ph = this.phaseService;
    const listening = ph.listening;
    let a: number;
    if (this.present) {
      a = this.isEcho && listening ? CHORUS_ECHO_LISTEN_ALPHA : UNSTRUNG_ALPHA;
    } else a = listening ? UNSTRUNG_GHOST_ALPHA : 0;
    const k = this.telegraphProgress();
    if (k >= 0) {
      const strobe = 0.5 + 0.5 * Math.sin(TAU * FLICKER_STROBE_HZ * this.now);
      // Leaving the player's layer fades out; arriving fades in, never past half.
      a = this.present
        ? lerp(a, UNSTRUNG_ALPHA_LOW, k) * (0.6 + 0.4 * strobe)
        : lerp(a, UNSTRUNG_ALPHA * 0.5, k) * (0.4 + 0.6 * strobe);
    }
    if (this.smeared) {
      const strobe = 0.5 + 0.5 * Math.sin(TAU * FLICKER_STROBE_HZ * 2 * this.now);
      a = UNSTRUNG_ALPHA_LOW * (0.5 + strobe);
    }
    return a;
  }

  private draw(): void {
    this.setAlpha(this.computeAlpha());
  }

  private setAlpha(a: number): void {
    this.renderMode = RENDER_TRANS_ALPHA;
    this.renderAlpha = Math.max(0, Math.min(255, Math.round(a)));
  }

  private drawResolve(): void {
    if (this.deadAt < 0) return;
    const k = (this.now - this.deadAt) / RESOLVE_TIME;
    this.setAlpha(this.resolveAlpha * Math.max(0, 1 - k));
    if (k >= 1.05) this.sp.remove(this);
  }

  // ─── Death: they resolve ────────────────────────────────────────────────────────────────────

  protected override onDeath(): void {
    this.deadAt = this.now;
    this.grabStart = -1;
    this.resolveAlpha = Math.max(this.renderAlpha, this.present ? UNSTRUNG_ALPHA * 0.8 : 0);
    if (!this.isEcho) harmonicSounds.sfx('misc.soft', { entity: this.id, rate: 0.7, volume: 0.8 });
  }

  /** Dissolves without the person's `OnDeath` (chorus echoes when the real one is gone). */
  protected resolveQuietly(): void {
    if (this.dead) return;
    this.dead = true;
    this.health = 0;
    this.stopMoving();
    this.burstLeft = 0;
    this.squadRef?.leave(this);
    this.sp.collision.removeBox(this);
    this.onDeath();
    this.playAnim('die', false, true);
    this.takeDamage = DAMAGE_NO;
  }
}

// ─── The Drifter ──────────────────────────────────────────────────────────────────────────────

export class UnstrungDrifter extends UnstrungNpc {
  readonly profile: EnemyProfile = DRIFTER;
  readonly grab: GrabDef = DRIFTER_GRAB;
}

// ─── The Stutter ──────────────────────────────────────────────────────────────────────────────

export class UnstrungStutter extends UnstrungNpc {
  readonly profile: EnemyProfile = STUTTER;
  readonly grab: GrabDef = STUTTER_GRAB;
  /** `pause`: still and hittable; `windup`: blurring, immune, about to skip. */
  private stage: 'pause' | 'windup' = 'pause';
  private stageUntil = 0;
  /** Skips made so far. */
  skips = 0;
  private lastSkipDistance = 0;

  override get smeared(): boolean {
    return this.stage === 'windup';
  }

  /** Whether the body is in the still window after a skip (the moment to shoot it). */
  get pausing(): boolean {
    return this.stage === 'pause';
  }

  /** Horizontal distance covered by the last skip (for tests and effects). */
  get lastSkip(): number {
    return this.lastSkipDistance;
  }

  override spawn(): void {
    super.spawn();
    this.stageUntil = this.now + this.pauseTime();
  }

  private pauseTime(): number {
    return STUTTER_PAUSE + hash01(UNSTRUNG_SEED, this.id, this.skips, 31) * STUTTER_PAUSE_JITTER;
  }

  protected override unstrungThink(): void {
    if (this.brain.asleep || this.brain.state === 'idle' || this.senses.playerDead) return;
    if (this.grabStart >= 0) return;
    const now = this.now;
    if (now < this.stageUntil) return;
    if (this.stage === 'pause') {
      // Close enough to grab: stay put and strike instead.
      if (this.playerNear(STUTTER_STOP_RANGE)) return;
      this.stage = 'windup';
      this.stageUntil = now + STUTTER_WINDUP;
      this.playAnim('run', true);
      return;
    }
    this.skip();
    this.stage = 'pause';
    this.stageUntil = now + this.pauseTime();
    this.playAnim('idle', true);
  }

  /** One skip toward the player along the nav path, never nearer than `STUTTER_STOP_RANGE`. */
  private skip(): void {
    const p = this.sp.player;
    const startX = this.origin.x;
    const startY = this.origin.y;
    const path = this.ai.nav().findPath(this.origin, p.origin) ?? [copy(vec3(), p.origin)];
    let budget = STUTTER_SKIP_DISTANCE;
    const stop = (): boolean =>
      Math.hypot(p.origin.x - this.origin.x, p.origin.y - this.origin.y) <= STUTTER_STOP_RANGE;
    for (const wp of path) {
      while (budget > 0 && !stop()) {
        const dx = wp.x - this.origin.x;
        const dy = wp.y - this.origin.y;
        const d = Math.hypot(dx, dy);
        if (d < 4) break;
        const step = Math.min(24, d, budget);
        goalTmp.x = this.origin.x + (dx / d) * step;
        goalTmp.y = this.origin.y + (dy / d) * step;
        goalTmp.z = this.origin.z;
        if (!stepMove(this.sp, this, this.origin, goalTmp, true)) {
          budget = 0;
          break;
        }
        budget -= step;
      }
      if (budget <= 0 || stop()) break;
    }
    this.lastSkipDistance = Math.hypot(this.origin.x - startX, this.origin.y - startY);
    if (this.lastSkipDistance > 1) {
      this.skips++;
      this.angles.y = this.yawTo(p.origin);
      harmonicSounds.sfx('unstrung.voice', {
        entity: this.id,
        rate: VOICE_RATE * 1.4,
        volume: VOICE_VOLUME * 0.5,
      });
    }
  }
}

// ─── The Chorus ───────────────────────────────────────────────────────────────────────────────

/** An echo: looks and walks like the person, takes no damage, hurts for half. */
export class UnstrungEcho extends UnstrungNpc {
  readonly profile: EnemyProfile = CHORUS;
  readonly grab: GrabDef = CHORUS_GRAB;
  /** The real person this is an echo of (set before spawn by the chorus). */
  real: UnstrungChorus | null = null;
  private nextHitCueAt = 0;

  protected override leader(): UnstrungNpc {
    return this.real && !this.real.removed ? this.real : this;
  }

  protected override get isEcho(): boolean {
    return true;
  }

  protected override get damageScale(): number {
    return ECHO_DAMAGE_SCALE;
  }

  override acceptsDamage(d: HarmonicDamage): boolean {
    void d;
    // Only the real one is hurt; the echo answers softly so the player can tell.
    if (this.present && !this.dead && this.now >= this.nextHitCueAt) {
      this.nextHitCueAt = this.now + ECHO_HIT_COOLDOWN;
      harmonicSounds.sfx('unstrung.voice', { entity: this.id, rate: 1.5, volume: 0.35 });
    }
    return false;
  }

  override simulate(): void {
    const r = this.real;
    if (r && !this.dead) {
      // The shared health pool: an echo shows the person's health.
      this.health = r.health;
      this.maxHealth = r.maxHealth;
      if (r.dead) {
        this.resolveQuietly();
      }
    }
    super.simulate();
  }

  override die(): void {
    this.resolveQuietly();
  }

  /** The person is gone: the echo resolves without an `OnDeath` of its own. */
  dissolve(): void {
    this.resolveQuietly();
  }
}

export class UnstrungChorus extends UnstrungNpc {
  readonly profile: EnemyProfile = CHORUS;
  readonly grab: GrabDef = CHORUS_GRAB;
  readonly echoes: UnstrungEcho[] = [];

  override spawn(): void {
    super.spawn();
    const people = Math.max(1, Math.round(this.kvNumber('count', CHORUS_COUNT)));
    const start = hash01(UNSTRUNG_SEED, this.id, 5) * TAU;
    for (let i = 1; i < people; i++) {
      const spot = this.echoSpot(start + (TAU * i) / people);
      const echo = this.sp.spawnEntity('npc_unstrung_echo', (e) => {
        copy(e.origin, spot);
        copy(e.angles, this.angles);
        (e as unknown as UnstrungEcho).real = this;
      }) as unknown as UnstrungEcho;
      this.echoes.push(echo);
    }
  }

  /** A walkable spot near the real one in direction `angle` (its own place when boxed in). */
  private echoSpot(angle: number): Vec3 {
    for (const r of [CHORUS_SPREAD, CHORUS_SPREAD * 0.6]) {
      const o = copy(vec3(), this.origin);
      goalTmp.x = this.origin.x + Math.cos(angle) * r;
      goalTmp.y = this.origin.y + Math.sin(angle) * r;
      goalTmp.z = this.origin.z;
      if (stepMove(this.sp, this, o, goalTmp, false)) return o;
    }
    return copy(vec3(), this.origin);
  }

  /** Whether the player is listening and this is the person they can tell from the echoes. */
  get revealed(): boolean {
    return this.present && this.phaseService.listening;
  }

  protected override onDeath(): void {
    super.onDeath();
    for (const e of this.echoes) if (!e.removed) e.dissolve();
  }
}

registerSp(UnstrungDrifter, 'npc_unstrung_drifter');
registerSp(UnstrungStutter, 'npc_unstrung_stutter');
registerSp(UnstrungChorus, 'npc_unstrung_chorus');
registerSp(UnstrungEcho, 'npc_unstrung_echo');
