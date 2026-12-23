import { describe, expect, it } from 'vitest';
import { heightAt } from '../engine/terrain';
import { World } from '../engine/world';
import { canShop, compass, danger, promptFor } from './hud';
import type { View } from './scene/stage';

function view(change: (w: World) => void = () => {}): View {
  const w = new World(2);
  w.join('me', 'Me');
  change(w);
  const snap = w.snapshot();
  const me = snap.divers[0]!;
  return { snap, me, body: { ...me, speed: 0, vy: 0, ground: true }, yaw: 0, noise: 0, inSquall: 0 };
}
const stand = (w: World, p: { x: number; z: number }): void =>
  void Object.assign(w.divers.get('me')!, { x: p.x, z: p.z, y: heightAt(p.x, p.z) });

describe('HUD logic', () => {
  it('offers the cutter at a bloom until the satchel is full', () => {
    expect(promptFor(view((w) => stand(w, w.blooms[0]!)))).toBe('cut');
    const full = view((w) => {
      stand(w, w.blooms[0]!);
      w.divers.get('me')!.salt = 60;
    });
    expect(promptFor(full)).toBe('full');
  });
  it('offers the pilot seat, then the back seat', () => {
    expect(promptFor(view((w) => stand(w, w.moths[0]!)))).toBe('board');
    const taken = view((w) => {
      stand(w, w.moths[0]!);
      w.moths[0]!.pilot = 'someone';
    });
    expect(promptFor(taken)).toBe('ride');
  });
  it('puts a point on the right hand at the right of the strip', () => {
    // Facing +z, the right hand is toward -x.
    const v = view((w) => {
      stand(w, { x: 0, z: -200 });
      Object.assign(w.blooms[0]!, { x: -60, z: -100 });
    });
    expect(compass(v).find((m) => m.metres === 117)!.at).toBeGreaterThan(0);
    expect(compass(v).find((m) => m.kind === 'home')!.at).toBeCloseTo(0);
  });
  it('opens the workshop at the outpost and reads the keelback', () => {
    expect(canShop(view())).toBe(true);
    expect(danger(view())).toBe('calm');
    expect(danger(view((w) => Object.assign(w.keel, { st: 'warn', x: 10, z: 10 })))).toBe('under');
  });
});
