/**
 * The souls that rise behind today's leader: a few dozen teal motes, as souls lift off a fallen trooper in the game,
 * drifting up with a sway and fading in and out. A pointer over the lead draws the near ones in, and a mote that reaches
 * it is collected (it fades out and a new one starts at the bottom). Pure state and a draw over a minimal 2D surface, so
 * it runs in the worker (ui/souls.worker.ts) and in tests alike; it allocates nothing per step.
 *
 * Cost: at most {@link MAX_SOULS} sprite copies a frame into a canvas the size of the lead, at a pixel ratio held to
 * 1.5, 30 times a second, off the main thread, and only while the lead is on screen in a visible, focused tab with
 * motion allowed.
 */

export const MAX_SOULS = 36;
/** One mote per this many CSS square pixels of the lead, between the bounds below. */
const AREA_PER_SOUL = 15000;
const MIN_SOULS = 10;
/** The pull a pointer has on a mote, and how near it must be. */
const PULL_RADIUS = 150;
const PULL = 220;
const COLLECT_RADIUS = 14;

export interface SoulField {
  w: number;
  h: number;
  count: number;
  x: Float32Array;
  y: Float32Array;
  /** Rise speed, px/s (negative is up). */
  vy: Float32Array;
  /** Extra velocity from the pointer's pull, decaying. */
  px: Float32Array;
  py: Float32Array;
  r: Float32Array;
  sway: Float32Array;
  freq: Float32Array;
  phase: Float32Array;
  age: Float32Array;
  life: Float32Array;
  /** 1 while being collected: the mote fades out fast, then respawns. */
  taken: Uint8Array;
  seed: number;
}

/** The minimal canvas surface the draw needs (an OffscreenCanvasRenderingContext2D satisfies it). */
export interface SoulPainter<Sprite> {
  globalAlpha: number;
  clearRect(x: number, y: number, w: number, h: number): void;
  drawImage(image: Sprite, dx: number, dy: number, dw: number, dh: number): void;
}

/** A small deterministic generator (mulberry32), so tests and the worker see the same field for one seed. */
function rand(field: SoulField): number {
  field.seed = (field.seed + 0x6d2b79f5) | 0;
  let t = field.seed;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}

export function soulCount(w: number, h: number): number {
  return Math.max(MIN_SOULS, Math.min(MAX_SOULS, Math.round((w * h) / AREA_PER_SOUL)));
}

export function createSoulField(w: number, h: number, seed = 1): SoulField {
  const field: SoulField = {
    w,
    h,
    count: 0,
    x: new Float32Array(MAX_SOULS),
    y: new Float32Array(MAX_SOULS),
    vy: new Float32Array(MAX_SOULS),
    px: new Float32Array(MAX_SOULS),
    py: new Float32Array(MAX_SOULS),
    r: new Float32Array(MAX_SOULS),
    sway: new Float32Array(MAX_SOULS),
    freq: new Float32Array(MAX_SOULS),
    phase: new Float32Array(MAX_SOULS),
    age: new Float32Array(MAX_SOULS),
    life: new Float32Array(MAX_SOULS),
    taken: new Uint8Array(MAX_SOULS),
    seed,
  };
  resizeSoulField(field, w, h);
  // Start part-way through their lives, so the first frame is not every mote at the bottom.
  for (let i = 0; i < field.count; i++) field.age[i] = rand(field) * field.life[i]!;
  return field;
}

function spawn(field: SoulField, i: number, anywhere: boolean): void {
  field.x[i] = rand(field) * field.w;
  field.y[i] = anywhere ? rand(field) * field.h : field.h + 8 + rand(field) * 24;
  field.vy[i] = -(14 + rand(field) * 22);
  field.px[i] = 0;
  field.py[i] = 0;
  field.r[i] = 1.6 + rand(field) * 2.6;
  field.sway[i] = 6 + rand(field) * 16;
  field.freq[i] = 0.4 + rand(field) * 0.9;
  field.phase[i] = rand(field) * Math.PI * 2;
  field.age[i] = 0;
  field.life[i] = 4 + rand(field) * 5;
  field.taken[i] = 0;
}

/** Fit the field to a new size: the count follows the area, and motes are placed anew across it. */
export function resizeSoulField(field: SoulField, w: number, h: number): void {
  field.w = Math.max(1, w);
  field.h = Math.max(1, h);
  field.count = soulCount(field.w, field.h);
  for (let i = 0; i < field.count; i++) spawn(field, i, true);
}

/**
 * Advance by `dt` seconds. `pointer` is in the field's CSS pixels, or null when no pointer is over the lead.
 * Returns how many motes were collected this step.
 */
export function stepSoulField(field: SoulField, dt: number, pointer: { x: number; y: number } | null): number {
  let collected = 0;
  const decay = Math.exp(-2.5 * dt);
  for (let i = 0; i < field.count; i++) {
    field.age[i]! += field.taken[i] ? dt * 4 : dt;
    if (pointer && !field.taken[i]) {
      const dx = pointer.x - field.x[i]!;
      const dy = pointer.y - field.y[i]!;
      const d = Math.hypot(dx, dy);
      if (d < COLLECT_RADIUS) {
        field.taken[i] = 1;
        // Finish the life from here: the fade below takes the rest at four times the pace.
        field.age[i] = Math.max(field.age[i]!, field.life[i]! * 0.75);
        collected++;
      } else if (d < PULL_RADIUS) {
        const k = (PULL * (1 - d / PULL_RADIUS) * dt) / d;
        field.px[i]! += dx * k;
        field.py[i]! += dy * k;
      }
    }
    field.px[i]! *= decay;
    field.py[i]! *= decay;
    field.x[i]! += field.px[i]! * dt;
    field.y[i]! += (field.vy[i]! + field.py[i]!) * dt;
    if (field.age[i]! >= field.life[i]! || field.y[i]! < -12) spawn(field, i, false);
  }
  return collected;
}

/** Fade in over the first fifth of a life and out over the last two fifths. */
export function soulAlpha(age: number, life: number): number {
  const t = life > 0 ? age / life : 1;
  if (t <= 0 || t >= 1) return 0;
  if (t < 0.2) return t / 0.2;
  if (t > 0.6) return (1 - t) / 0.4;
  return 1;
}

/** Draw every mote as a copy of the glow sprite, seven times its radius across. */
export function drawSoulField<Sprite>(field: SoulField, ctx: SoulPainter<Sprite>, sprite: Sprite, timeS: number): void {
  ctx.clearRect(0, 0, field.w, field.h);
  for (let i = 0; i < field.count; i++) {
    const a = soulAlpha(field.age[i]!, field.life[i]!);
    if (a <= 0.01) continue;
    const x = field.x[i]! + Math.sin(timeS * field.freq[i]! + field.phase[i]!) * field.sway[i]!;
    const size = field.r[i]! * 7;
    ctx.globalAlpha = a * 0.85;
    ctx.drawImage(sprite, x - size / 2, field.y[i]! - size / 2, size, size);
  }
  ctx.globalAlpha = 1;
}
