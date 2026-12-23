/** Pure HUD logic: which prompt to show and what goes on the compass. No React and no text, so it is easy to test. */
import { DIVER, MOTH, RAKE, BUOY } from '../engine/config';
import { DEW, OUTPOST, heightAt, onReef } from '../engine/terrain';
import { wrap } from '../engine/world';
import type { View } from './scene/stage';

export type Prompt =
  | 'cut'
  | 'full'
  | 'board'
  | 'ride'
  | 'empty'
  | 'dew'
  | 'takeoff'
  | 'land'
  | 'hook'
  | 'drop'
  | 'dead'
  | null;

export function promptFor(v: View): Prompt {
  const { snap, me, body } = v;
  const d = (p: { x: number; z: number }): number => Math.hypot(p.x - body.x, p.z - body.z);
  if (me.st === 'down' || me.st === 'rider') return null;
  if (me.st === 'pilot') {
    const m = snap.moths[me.moth];
    if (!m) return null;
    if (m.charge <= 0) return 'dead';
    if (m.hook) return snap.blooms.some((b) => d(b) < RAKE.bloomReach - 2) || d(OUTPOST) < OUTPOST.r - 8 ? 'drop' : null;
    const r = snap.rake;
    if (r.st !== 'lost' && r.st !== 'slung' && Math.hypot(d(r), body.y - r.y) < RAKE.hook) return 'hook';
    const high = body.y - heightAt(body.x, body.z);
    if (high < 0.8) return 'takeoff';
    return high < 6 && body.speed < 14 ? 'land' : null;
  }
  const moth = snap.moths.find((m) => d(m) < MOTH.reach && !(m.pilot && m.rider));
  if (moth) return moth.pilot ? 'ride' : 'board';
  if (snap.rake.st !== 'lost' && snap.rake.salt >= 1 && d(snap.rake) < RAKE.reach) return 'empty';
  if (DEW.some((p, i) => snap.dew[i] && d(p) < DIVER.reach)) return 'dew';
  if (snap.blooms.some((b) => d(b) < DIVER.reach)) return me.salt >= DIVER.satchel - 0.5 ? 'full' : 'cut';
  return null;
}

export type MarkKind = 'home' | 'bloom' | 'keel' | 'rake' | 'moth' | 'mate' | 'reef';
export interface Mark {
  key: string;
  kind: MarkKind;
  /** Position on the strip, -1 at the left edge to 1 at the right. */
  at: number;
  metres: number;
  c?: number;
}

const HALF_FIELD = 1.15;

export function compass(v: View): Mark[] {
  const { snap, me, body } = v;
  const out: Mark[] = [];
  const add = (key: string, kind: MarkKind, p: { x: number; z: number }, keep = false, c?: number): void => {
    const off = wrap(v.yaw - Math.atan2(p.x - body.x, p.z - body.z)) / HALF_FIELD;
    if (Math.abs(off) > 1 && !keep) return;
    out.push({ key, kind, at: Math.max(-1, Math.min(1, off)), metres: Math.round(Math.hypot(p.x - body.x, p.z - body.z)), c });
  };
  add('home', 'home', OUTPOST, true);
  const near = [...snap.blooms].sort((a, b) => Math.hypot(a.x - body.x, a.z - body.z) - Math.hypot(b.x - body.x, b.z - body.z));
  near.slice(0, 3).forEach((b) => add(`b${b.id}`, 'bloom', b));
  if (snap.keel.st === 'hunt' || snap.keel.st === 'warn') add('keel', 'keel', snap.keel, true);
  if (snap.rake.st !== 'lost' && Math.hypot(snap.rake.x, snap.rake.z) > OUTPOST.r) add('rake', 'rake', snap.rake);
  if (me.st === 'foot')
    snap.moths.forEach((m, i) => {
      if (!m.pilot && Math.hypot(m.x, m.z) > OUTPOST.r) add(`m${i}`, 'moth', m);
    });
  for (const d of snap.divers) if (d.id !== me.id && d.st !== 'down') add(`d${d.id}`, 'mate', d, false, d.c);
  return out;
}

export type Danger = 'calm' | 'listening' | 'hunting' | 'under' | 'breach';

export function danger(v: View): Danger {
  const k = v.snap.keel;
  if (k.st === 'warn') return Math.hypot(k.x - v.body.x, k.z - v.body.z) < 40 ? 'under' : 'hunting';
  if (k.st === 'breach') return 'breach';
  if (k.st === 'hunt') return 'hunting';
  return k.anger > 0.12 && k.st === 'patrol' ? 'listening' : 'calm';
}

export const canShop = (v: View): boolean => v.me.st === 'foot' && Math.hypot(v.body.x, v.body.z) < OUTPOST.r;
export const sheltered = (v: View): boolean => onReef(v.body.x, v.body.z);
export const buoyFull = (v: View): boolean => v.me.buoys >= BUOY.max;
