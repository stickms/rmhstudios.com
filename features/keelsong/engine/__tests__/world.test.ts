import { describe, expect, it } from 'vitest';
import { BUOY, DIVER, KEELBACK, LANTERN_GOAL, MOTH, RAKE, WORLD_RADIUS } from '../config';
import { DEW, PILLARS, REEFS, heightAt, onReef } from '../terrain';
import type { WorldEvent } from '../types';
import { RAKE_PAD, World } from '../world';

const DT = 1 / 15;

function world(): World {
  const w = new World(5);
  w.join('a', 'Ada');
  w.snapshot();
  return w;
}
const run = (w: World, seconds: number, each?: () => void): WorldEvent[] => {
  const events: WorldEvent[] = [];
  for (let t = 0; t < seconds; t += DT) {
    each?.();
    w.step(DT);
    events.push(...w.snapshot().events);
  }
  return events;
};
const put = (w: World, id: string, x: number, z: number): void => {
  Object.assign(w.divers.get(id)!, { x, z, y: heightAt(x, z) });
};
const at = (x: number, z: number, cut = false) => ({ x, y: heightAt(x, z), z, yaw: 0, pitch: 0, roll: 0, cut });

describe('the sea floor', () => {
  it('is the same every time and keeps blooms off the coral', () => {
    expect(heightAt(123.4, -56.7)).toBe(heightAt(123.4, -56.7));
    for (const b of new World(9).blooms) expect(onReef(b.x, b.z)).toBe(false);
  });
  it('puts pillars and dew on reefs', () => {
    for (const p of [...PILLARS, ...DEW]) expect(onReef(p.x, p.z)).toBe(true);
  });
});

describe('poses', () => {
  it('lets a diver run and refuses a teleport', () => {
    const w = world();
    const d = w.divers.get('a')!;
    run(w, 1);
    const x0 = d.x;
    for (let i = 1; i <= 15; i++) {
      expect(w.pose('a', at(x0 + (DIVER.run / 15) * i, d.z))).toBe(true);
      w.step(DT);
    }
    expect(d.x - x0).toBeCloseTo(DIVER.run, 1);
    const warp = d.warp;
    expect(w.pose('a', at(400, 400))).toBe(false);
    expect(d.x).toBeLessThan(40);
    expect(d.warp).toBe(warp + 1);
  });
  it('cannot be outrun by splitting a dash into many small poses', () => {
    const w = world();
    const d = w.divers.get('a')!;
    const x0 = d.x;
    run(w, 1);
    for (let i = 0; i < 400; i++) w.pose('a', at(d.x + 1, d.z));
    expect(d.x - x0).toBeLessThan(DIVER.run + 3);
  });
  it('refuses numbers that are not numbers', () => {
    const w = world();
    expect(w.pose('a', { ...at(6, 10), x: Number.NaN })).toBe(false);
  });
});

describe('salt', () => {
  it('is cut from a bloom, carried home and banked', () => {
    const w = world();
    const bloom = w.blooms[0]!;
    put(w, 'a', bloom.x, bloom.z);
    run(w, 4, () => w.pose('a', at(bloom.x, bloom.z, true)));
    const carried = w.divers.get('a')!.salt;
    expect(carried).toBeGreaterThan(15);
    put(w, 'a', 5, 5);
    const events = run(w, 0.2);
    expect(events.find((e) => e.e === 'bank')).toMatchObject({ salt: Math.floor(carried) });
    expect(w.bank).toBe(Math.floor(carried));
  });
  it('lights the lantern on everything ever banked, even after spending', () => {
    const w = world();
    const d = w.divers.get('a')!;
    let lit = 0;
    for (let i = 0; i < 10; i++) {
      d.salt = 50;
      lit += run(w, DT).filter((e) => e.e === 'lantern').length;
      if (i === 2) w.act('a', { a: 'buy', id: 'cutter' });
    }
    expect(w.built.has('cutter')).toBe(true);
    expect(w.total).toBeGreaterThan(LANTERN_GOAL);
    expect(lit).toBe(1);
  });
  it('will not sell an upgrade twice or on credit', () => {
    const w = world();
    w.act('a', { a: 'buy', id: 'flask' });
    expect(w.built.size).toBe(0);
    w.bank = 200;
    w.act('a', { a: 'buy', id: 'flask' });
    w.act('a', { a: 'buy', id: 'flask' });
    expect(w.bank).toBe(160);
  });
});

describe('the keelback', () => {
  it('comes for a diver who cuts and never moves', () => {
    const w = world();
    const b = w.blooms[0]!;
    b.salt = b.max = 1e6;
    put(w, 'a', b.x, b.z);
    const events = run(w, 90, () => {
      const d = w.divers.get('a')!;
      if (d.st === 'foot' && !w.atOutpost(d)) {
        d.salt = 0;
        d.water = 100;
        w.pose('a', at(d.x, d.z, true));
      }
    });
    const kinds = events.map((e) => e.e);
    expect(kinds).toContain('warn');
    expect(kinds).toContain('swallowed');
    expect(kinds.indexOf('warn')).toBeLessThan(kinds.indexOf('swallowed'));
  });
  it('leaves someone standing still alone, and cannot reach coral', () => {
    const w = world();
    put(w, 'a', 150, 200);
    const quiet = run(w, 60, () => (w.divers.get('a')!.water = 100));
    expect(quiet.some((e) => e.e === 'swallowed')).toBe(false);
    run(w, 200, () => expect(onReef(w.keel.x, w.keel.z) && w.keel.st !== 'rest').toBe(false));
  });
  it('gives enough warning to run clear', () => {
    expect(KEELBACK.warn * DIVER.run).toBeGreaterThan(KEELBACK.bite);
  });
  it('prefers a bell buoy to a cutter', () => {
    const w = world();
    const b = w.blooms[0]!;
    b.salt = 1e6;
    put(w, 'a', b.x, b.z);
    Object.assign(w.keel, { x: b.x + 90, z: b.z + 40 });
    w.buoys.push({ id: 999, x: b.x + 70, z: b.z + 70, left: BUOY.rings });
    let near = Infinity;
    run(w, 14, () => {
      w.pose('a', at(b.x, b.z, true));
      near = Math.min(near, Math.hypot(w.keel.x - b.x - 70, w.keel.z - b.z - 70));
    });
    expect(near).toBeLessThan(14);
    expect(w.divers.get('a')!.st).toBe('foot');
  });
});

describe('moths and the rake', () => {
  it('seats a pilot then a rider, and hands over the controls', () => {
    const w = world();
    w.join('b', 'Bo');
    const m = w.moths[0]!;
    put(w, 'a', m.x, m.z);
    put(w, 'b', m.x, m.z);
    w.act('a', { a: 'use' });
    w.act('b', { a: 'use' });
    expect([m.pilot, m.rider]).toEqual(['a', 'b']);
    w.leave('a');
    expect([m.pilot, m.rider]).toEqual(['b', '']);
    expect(w.divers.get('b')!.st).toBe('pilot');
  });
  it('carries the rake to a bloom, rakes it and brings the salt home', () => {
    const w = world();
    const m = w.moths[0]!;
    put(w, 'a', m.x, m.z);
    w.act('a', { a: 'use' });
    const fly = (x: number, z: number): void => {
      const d = w.divers.get('a')!;
      Object.assign(d, { x, z, y: heightAt(x, z) + 12 });
      Object.assign(m, { x, z, y: heightAt(x, z) + 12 });
    };
    fly(RAKE_PAD.x, RAKE_PAD.z);
    w.act('a', { a: 'hook' });
    expect(w.rake.st).toBe('slung');
    const b = w.blooms[0]!;
    fly(b.x, b.z);
    run(w, DT);
    w.act('a', { a: 'hook' });
    Object.assign(w.keel, { x: -800, z: 0 });
    run(w, 8);
    expect(w.rake.st).toBe('raking');
    expect(w.rake.salt).toBeGreaterThan(RAKE.perSecond * 7);
    w.act('a', { a: 'hook' });
    fly(RAKE_PAD.x, RAKE_PAD.z);
    run(w, DT);
    w.act('a', { a: 'hook' });
    run(w, 0.3);
    expect(w.bank).toBeGreaterThan(40);
  });
  it('will not let anyone step out in the air', () => {
    const w = world();
    const m = w.moths[0]!;
    put(w, 'a', m.x, m.z);
    w.act('a', { a: 'use' });
    m.y += 40;
    w.act('a', { a: 'use' });
    expect(w.divers.get('a')!.st).toBe('pilot');
    expect(MOTH.ceiling).toBeGreaterThan(KEELBACK.biteHeight);
  });
});

describe('a long shift', () => {
  it('holds its invariants through an hour of random play', () => {
    const w = new World(3);
    for (const id of 'abcdefgh') expect(w.join(id, id)).toBe(true);
    expect(w.join('i', 'i')).toBe(false);
    let seed = 1;
    const r = (): number => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const acts = [{ a: 'use' }, { a: 'hook' }, { a: 'buoy' }, { a: 'buyBuoy' }, { a: 'buy', id: 'wings' }] as const;
    for (let i = 0; i < 3600 * 5; i++) {
      for (const d of w.divers.values()) {
        const s = d.st === 'pilot' ? 8 : 1.5;
        w.pose(d.id, { ...at(d.x + (r() - 0.45) * s, d.z + (r() - 0.45) * s, r() > 0.4), y: d.y + (r() - 0.4) * 5 });
        if (r() > 0.97) w.act(d.id, acts[Math.floor(r() * acts.length)]!);
      }
      w.step(0.2);
      const s = w.snapshot();
      expect(s.blooms.length).toBe(16);
      for (const d of s.divers) {
        if (!Number.isFinite(d.x + d.y + d.z + d.hp + d.water) || d.salt > DIVER.satchel || Math.hypot(d.x, d.z) > WORLD_RADIUS + 10)
          throw new Error(`bad diver at ${i}: ${JSON.stringify(d)}`);
      }
      for (const [n, m] of s.moths.entries())
        for (const id of [m.pilot, m.rider])
          if (id && s.divers.find((d) => d.id === id)?.moth !== n) throw new Error(`ghost seat at ${i}`);
      if (s.rake.st === 'slung' && !s.moths.some((m) => m.hook)) throw new Error(`rake hangs on nothing at ${i}`);
    }
    expect(REEFS.length).toBe(10);
  });
});
