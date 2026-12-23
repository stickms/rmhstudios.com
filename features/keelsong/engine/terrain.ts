/**
 * The dry sea floor: one deterministic height function plus the reefs, pillars and salt sites that stand on it.
 * The hub, the browser's movement code and the height texture the renderer bakes all read this file, so a foot, a
 * server check and a pixel agree on where the ground is.
 */
import { WORLD_RADIUS } from './config';

export interface Reef {
  id: string;
  x: number;
  z: number;
  r: number;
  h: number;
}

/** Solid coral ground. The keelback cannot dig under it and a squall breaks against it. */
export const REEFS: readonly Reef[] = [
  { id: 'lantern', x: 0, z: 0, r: 62, h: 9 },
  { id: 'gannet', x: 250, z: -120, r: 40, h: 11 },
  { id: 'cinder', x: -210, z: -230, r: 46, h: 13 },
  { id: 'mother', x: -330, z: 140, r: 54, h: 15 },
  { id: 'tines', x: 110, z: 310, r: 38, h: 10 },
  { id: 'far', x: 480, z: 210, r: 50, h: 14 },
  { id: 'bell', x: 330, z: -470, r: 44, h: 12 },
  { id: 'drowned', x: -120, z: -580, r: 48, h: 12 },
  { id: 'west', x: -640, z: -150, r: 56, h: 16 },
  { id: 'south', x: -260, z: 560, r: 46, h: 12 },
];
export const OUTPOST = REEFS[0]!;

/** Seeded generator (mulberry32). */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function hash(ix: number, iz: number): number {
  let h = Math.imul(ix, 374761393) + Math.imul(iz, 668265263);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

export function noise(x: number, z: number): number {
  const ix = Math.floor(x);
  const iz = Math.floor(z);
  const fx = x - ix;
  const fz = z - iz;
  const u = fx * fx * (3 - 2 * fx);
  const v = fz * fz * (3 - 2 * fz);
  const a = hash(ix, iz);
  const b = hash(ix + 1, iz);
  const c = hash(ix, iz + 1);
  const d = hash(ix + 1, iz + 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}

export const smooth = (a: number, b: number, x: number): number => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/** One train of dunes: a long windward slope, a knife crest, a short slip face. */
function duneTrain(phase: number): number {
  const f = phase - Math.floor(phase);
  return f < 0.72 ? smooth(0, 0.8, f) * 1.02 : 1 - smooth(0.72, 1, f);
}

export function heightAt(x: number, z: number): number {
  const swell = (noise(x / 310 + 7, z / 310 - 3) - 0.5) * 26;
  const warp = noise(x / 170 + 40, z / 170 + 11) * 2.6;
  const field = smooth(0.28, 0.72, noise(x / 260 - 9, z / 260 + 21));
  const big = duneTrain((x * 0.86 + z * 0.51) / 108 + warp) * (4 + 13 * field);
  const small = duneTrain((x * 0.62 - z * 0.78) / 41 + noise(x / 60, z / 60) * 1.4) * 2.1 * (1 - field * 0.6);
  let h = swell + big + small;
  for (const reef of REEFS) {
    const dx = x - reef.x;
    const dz = z - reef.z;
    const reach = reef.r * 1.7;
    if (dx * dx + dz * dz > reach * reach) continue;
    const d = Math.hypot(dx, dz) + (noise(x / 17, z / 17) - 0.5) * reef.r * 0.3;
    const k = 1 - smooth(reef.r * 0.8, reef.r * 1.35, d);
    const top = reef.h + (noise(x / 13 + 3, z / 13) - 0.5) * (reef === OUTPOST ? 1 : 3);
    h += (top - h) * k;
  }
  return h;
}

/** True on coral: safe from the keelback, sheltered from the squall. */
export function onReef(x: number, z: number): boolean {
  return REEFS.some((r) => (x - r.x) ** 2 + (z - r.z) ** 2 < r.r * r.r);
}

export interface Pillar {
  x: number;
  z: number;
  r: number;
  h: number;
  spin: number;
}

function makePillars(): Pillar[] {
  const out: Pillar[] = [];
  const rand = rng(1187);
  for (const reef of REEFS) {
    const n = reef === OUTPOST ? 9 : 11;
    for (let i = 0; i < n; i++) {
      const a = (i / n) * Math.PI * 2 + rand() * 0.45;
      // The outpost keeps its middle clear for the hull, the landing deck and the way in.
      const d = reef.r * (reef === OUTPOST ? 0.78 + rand() * 0.16 : 0.25 + rand() * 0.66);
      const r = 2.2 + rand() * 4.2;
      if (reef === OUTPOST && Math.cos(a - 1.2) > 0.72) continue;
      out.push({
        x: reef.x + Math.cos(a) * d,
        z: reef.z + Math.sin(a) * d,
        r,
        h: r * (1.6 + rand() * 2.6),
        spin: rand() * 6.28,
      });
    }
  }
  return out;
}
export const PILLARS: readonly Pillar[] = makePillars();

/** Pods of dew that grow in reef shade, two or three to a reef. */
export const DEW: readonly { x: number; z: number }[] = (() => {
  const rand = rng(77);
  const out: { x: number; z: number }[] = [];
  for (const reef of REEFS.slice(1)) {
    for (let i = 0; i < 3; i++) {
      for (let tries = 0; tries < 20; tries++) {
        const a = rand() * 6.28;
        const d = reef.r * (0.2 + rand() * 0.5);
        const x = reef.x + Math.cos(a) * d;
        const z = reef.z + Math.sin(a) * d;
        if (PILLARS.some((p) => Math.hypot(p.x - x, p.z - z) < p.r + 1.5)) continue;
        out.push({ x, z });
        break;
      }
    }
  }
  return out;
})();

/** A bloom needs open sand, well off every reef. */
export function pickBloomSite(rand: () => number, taken: readonly { x: number; z: number }[]): { x: number; z: number } {
  let best = { x: 150, z: 60 };
  for (let i = 0; i < 60; i++) {
    const a = rand() * Math.PI * 2;
    const d = 130 + Math.sqrt(rand()) * (WORLD_RADIUS - 260);
    const x = Math.cos(a) * d;
    const z = Math.sin(a) * d;
    if (REEFS.some((r) => Math.hypot(r.x - x, r.z - z) < r.r + 45)) continue;
    best = { x, z };
    if (taken.every((t) => Math.hypot(t.x - x, t.z - z) > 90)) break;
  }
  return best;
}
