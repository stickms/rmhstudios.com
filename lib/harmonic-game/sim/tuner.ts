/**
 * The Tuner (plan H2.5; story.md "The Tuner"): a hand-built resonance fork. It never damages.
 *
 *   primary   SHIFT   flip the aimed tagged object between the 1971 and 2030 layers (`tunable 1`
 *                     on any entity, or the `harmonic_tunable` brush entity). Costs charge.
 *   secondary LISTEN  reveal the other layer as a ghost for `listenDuration` seconds (the phase
 *                     service's `listening`). Costs charge, then a short cooldown.
 *   pull(ent)         the API the Unstrung (H2.3) use: move an out-of-layer NPC into the player's
 *                     layer so it can be fought.
 *
 * Charge regenerates `regenRate`/s once `regenDelay` seconds have passed since the last use (and
 * not while listening). The weapon system (weapons.ts, id `tuner`) maps the buttons; everything
 * here is also callable directly (tests, scripts). Every number is in `TUNER`.
 *
 * A shift can never trap the player: if bringing the object into the player's layer would make a
 * solid that overlaps the player's hull, the shift is refused (`obstructed`) and undone.
 *
 * Deterministic: time is `world.curtime`. No DOM.
 */
import { MASK_SHOT } from '../../tf2-game/core/constants';
import { emptyTrace, NO_ENTITY } from '../../tf2-game/core/types';
import { angleVectors, vec3 } from '../../tf2-game/core/vec';
import type { Entity } from '../../tf2-game/sim/entity';
import { registerSp } from '../../sp-game/entities/base';
import { FuncBrush } from '../../sp-game/entities/brush';
import type { SpWorld } from '../../sp-game/world/sp-world';
import { harmonicSounds } from '../audio/events';
import {
  attachPhase,
  getPhase,
  otherLayer,
  type EntityLayer,
  type PhaseLayer,
  type PhaseService,
} from './phase';

/** Every Tuner number. Units: Source inches, seconds, charge points. */
export const TUNER = {
  /** Full charge. */
  chargeMax: 100,
  /** Charge a shift costs. */
  shiftCost: 40,
  /** Charge a listen costs. */
  listenCost: 20,
  /** Charge pulling an NPC into the player's layer costs. */
  pullCost: 35,
  /** How far the aim trace reaches for a shiftable object. */
  shiftRange: 512,
  /** Seconds between two shifts. */
  shiftCooldown: 0.5,
  /** Seconds the other layer stays revealed. */
  listenDuration: 5,
  /** Seconds after a listen ENDS before it can be started again. */
  listenCooldown: 1.5,
  /** Seconds after any use before charge starts to come back. */
  regenDelay: 1.5,
  /** Charge points per second while regenerating. */
  regenRate: 16,
  /** An aimed object's box is grown by this much so thin doors are hittable. */
  aimSlack: 2,
} as const;

export type TunerRefusal =
  | 'no_charge'
  | 'cooldown'
  | 'no_target'
  | 'obstructed'
  | 'listening_cooldown'
  | 'already_listening'
  | 'not_shiftable'
  | 'same_layer';

export type TunerResult<T = object> = ({ ok: true } & T) | { ok: false; reason: TunerRefusal };

export interface TunerHud {
  charge: number;
  max: number;
  listening: boolean;
}

/** A `tunable 1` entity, or the `harmonic_tunable` brush entity. */
export function isTunable(e: Entity): boolean {
  return !e.removed && (e.classname === 'harmonic_tunable' || e.kvBool('tunable'));
}

/** Where a shift sends an object currently in `from`: the other of the two layers (`both` is pushed out of the player's). */
export function shiftTarget(from: EntityLayer, playerLayer: PhaseLayer): PhaseLayer {
  return from === 'both' ? otherLayer(playerLayer) : otherLayer(from);
}

const eye = vec3();
const fwd = vec3();
const right = vec3();
const up = vec3();
const tr = emptyTrace();
const end = vec3();

type V = { x: number; y: number; z: number };

/** Distance along the ray to the box (slab test), or null. */
function rayBox(o: V, d: V, min: V, max: V): number | null {
  let t0 = 0;
  let t1 = Infinity;
  for (const k of ['x', 'y', 'z'] as const) {
    if (Math.abs(d[k]) < 1e-9) {
      if (o[k] < min[k] || o[k] > max[k]) return null;
      continue;
    }
    let a = (min[k] - o[k]) / d[k];
    let b = (max[k] - o[k]) / d[k];
    if (a > b) [a, b] = [b, a];
    t0 = Math.max(t0, a);
    t1 = Math.min(t1, b);
    if (t0 > t1) return null;
  }
  return t0;
}

export class TunerService {
  private _charge: number = TUNER.chargeMax;
  private lastUseAt = -Infinity;
  private nextShiftAt = 0;
  private listenEndsAt = 0;
  private listenReadyAt = 0;
  private lastTick = -1;
  private wasReady = true;

  constructor(private readonly world: SpWorld) {}

  get phase(): PhaseService {
    return attachPhase(this.world);
  }

  get charge(): number {
    return this._charge;
  }

  get listening(): boolean {
    return this.phase.listening;
  }

  /** The HUD slice (`HarmonicHudState.tuner`). */
  hud(): TunerHud {
    return { charge: this._charge, max: TUNER.chargeMax, listening: this.phase.listening };
  }

  /** The layer indicator: only on levels that have layered content. */
  hudLayer(): PhaseLayer | undefined {
    const p = getPhase(this.world);
    return p && p.layeredModels().length > 0 ? p.currentLayer : undefined;
  }

  /** Test/script helper: set the charge. */
  setCharge(v: number): void {
    this._charge = Math.max(0, Math.min(TUNER.chargeMax, v));
    this.wasReady = this._charge >= TUNER.shiftCost;
  }

  /** Back to a full, idle Tuner (checkpoint reload; the phase service resets itself). */
  reset(): void {
    this._charge = TUNER.chargeMax;
    this.lastUseAt = -Infinity;
    this.nextShiftAt = 0;
    this.listenEndsAt = 0;
    this.listenReadyAt = 0;
    this.lastTick = -1;
    this.wasReady = true;
  }

  private canAfford(cost: number): boolean {
    return this._charge + 1e-6 >= cost;
  }

  private spend(cost: number): void {
    this._charge = Math.max(0, this._charge - cost);
    this.lastUseAt = this.world.curtime;
    this.wasReady = this._charge >= TUNER.shiftCost;
  }

  // ─── Aim ────────────────────────────────────────────────────────────────────

  /**
   * The nearest tunable object under the crosshair within `range`, whichever layer it is in (a
   * ghost can be aimed at), unless solid world stands in front of it.
   */
  findTarget(range: number = TUNER.shiftRange): { entity: Entity; distance: number } | null {
    const w = this.world;
    const p = w.player;
    p.eyePosition(eye);
    angleVectors(p.eyeAngles, fwd, right, up);
    let best: Entity | null = null;
    let bestT = Infinity;
    const s = TUNER.aimSlack;
    w.forEachEntity((e) => {
      if (e === p || !isTunable(e)) return;
      const t = rayBox(
        eye,
        fwd,
        {
          x: e.origin.x + e.mins.x - s,
          y: e.origin.y + e.mins.y - s,
          z: e.origin.z + e.mins.z - s,
        },
        {
          x: e.origin.x + e.maxs.x + s,
          y: e.origin.y + e.maxs.y + s,
          z: e.origin.z + e.maxs.z + s,
        },
      );
      if (t !== null && t <= range && t < bestT) {
        best = e;
        bestT = t;
      }
    });
    const hit = best as Entity | null;
    if (!hit) return null;
    // Solid world in front of the object blocks the aim (the object's own box is skipped).
    end.x = eye.x + fwd.x * bestT;
    end.y = eye.y + fwd.y * bestT;
    end.z = eye.z + fwd.z * bestT;
    w.collision.traceLine(
      eye,
      end,
      MASK_SHOT,
      (id) => id !== p.id && id !== hit.id && id !== NO_ENTITY,
      tr,
    );
    if (tr.fraction * bestT < bestT - s * 2 - 1) return null;
    return { entity: hit, distance: bestT };
  }

  // ─── Primary: shift ───────────────────────────────────────────────────────────

  /** Shifts the aimed object. */
  shift(): TunerResult<{ entity: Entity; to: PhaseLayer }> {
    if (this.world.curtime < this.nextShiftAt) return { ok: false, reason: 'cooldown' };
    if (!this.canAfford(TUNER.shiftCost)) return { ok: false, reason: 'no_charge' };
    const target = this.findTarget();
    if (!target) return { ok: false, reason: 'no_target' };
    return this.shiftEntity(target.entity);
  }

  /** Shifts a specific tunable entity (the aimed path, and puzzle scripts). */
  shiftEntity(ent: Entity): TunerResult<{ entity: Entity; to: PhaseLayer }> {
    const phase = this.phase;
    const w = this.world;
    if (!isTunable(ent)) return { ok: false, reason: 'not_shiftable' };
    if (!this.canAfford(TUNER.shiftCost)) return { ok: false, reason: 'no_charge' };
    const from = phase.getLayer(ent);
    const to = shiftTarget(from, phase.currentLayer);
    const wasFree = w.playerFits(w.player.origin);
    phase.setEntityLayer(ent, to);
    if (wasFree && ent.bspModel > 0 && !w.playerFits(w.player.origin)) {
      phase.setEntityLayer(ent, from); // it would embed the player: undo
      return { ok: false, reason: 'obstructed' };
    }
    this.spend(TUNER.shiftCost);
    this.nextShiftAt = w.curtime + TUNER.shiftCooldown;
    harmonicSounds.sfx('tuner.shift', { entity: w.player.id });
    return { ok: true, entity: ent, to };
  }

  // ─── Secondary: listen ──────────────────────────────────────────────────────

  listen(): TunerResult {
    const phase = this.phase;
    const now = this.world.curtime;
    if (phase.listening) return { ok: false, reason: 'already_listening' };
    if (now < this.listenReadyAt) return { ok: false, reason: 'listening_cooldown' };
    if (!this.canAfford(TUNER.listenCost)) return { ok: false, reason: 'no_charge' };
    this.spend(TUNER.listenCost);
    this.listenEndsAt = now + TUNER.listenDuration;
    this.listenReadyAt = this.listenEndsAt + TUNER.listenCooldown;
    phase.setListening(true);
    harmonicSounds.sfx('tuner.listen_on', { entity: this.world.player.id });
    return { ok: true };
  }

  // ─── Pull (H2.3's API) ───────────────────────────────────────────────────────

  /**
   * Moves an NPC that is out of the player's layer into it (so it can be hurt and can hurt). Costs
   * `pullCost`; `free` skips the cost (a scripted pull).
   */
  pull(ent: Entity, opts: { free?: boolean } = {}): TunerResult<{ entity: Entity }> {
    const phase = this.phase;
    if (ent.removed) return { ok: false, reason: 'not_shiftable' };
    const l = phase.getLayer(ent);
    if (l === 'both' || l === phase.currentLayer) return { ok: false, reason: 'same_layer' };
    if (!opts.free && !this.canAfford(TUNER.pullCost)) return { ok: false, reason: 'no_charge' };
    phase.setEntityLayer(ent, phase.currentLayer);
    if (!opts.free) this.spend(TUNER.pullCost);
    harmonicSounds.sfx('tuner.shift', { pos: ent.origin });
    return { ok: true, entity: ent };
  }

  // ─── Per tick ──────────────────────────────────────────────────────────────

  tick(): void {
    const now = this.world.curtime;
    const dt = this.lastTick < 0 ? 0 : Math.max(0, now - this.lastTick);
    this.lastTick = now;
    const phase = this.phase;
    if (phase.listening && now >= this.listenEndsAt) {
      phase.setListening(false);
      harmonicSounds.sfx('tuner.listen_off', { entity: this.world.player.id });
    }
    if (phase.listening || this._charge >= TUNER.chargeMax) return;
    if (now - this.lastUseAt < TUNER.regenDelay) return;
    this._charge = Math.min(TUNER.chargeMax, this._charge + TUNER.regenRate * dt);
    if (!this.wasReady && this._charge >= TUNER.shiftCost) {
      this.wasReady = true;
      harmonicSounds.sfx('tuner.charge_ready', { entity: this.world.player.id });
    }
  }
}

/** `harmonic_tunable`: a `func_brush` the Tuner can shift (put `layer` on its brushes or key). */
export class HarmonicTunable extends FuncBrush {}
registerSp(HarmonicTunable, 'harmonic_tunable');
