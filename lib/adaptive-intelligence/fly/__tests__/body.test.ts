// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { CONTROLLER, FEMUR, LEG_HIPS, TIBIA, chooseBehaviour, createWorld, drives, footTarget, knee, stepWorld } from '../body';
import { R, READOUTS } from '../protocol';

const rates = (set: Partial<Record<keyof typeof R, number>>) => {
  const r = new Float32Array(READOUTS.length);
  for (const [k, v] of Object.entries(set)) r[R[k as keyof typeof R]] = v!;
  return r;
};

describe('the controller', () => {
  it('walks on P9 and turns toward the side whose DNa02 fires more', () => {
    const w = createWorld();
    w.fly.heading = 0;
    stepWorld(w, 100, rates({ p9L: 100, p9R: 100, dna02L: 20 }));
    expect(w.fly.behaviour).toBe('walk');
    expect(w.fly.speed).toBeGreaterThan(5);
    expect(w.fly.turn).toBeGreaterThan(0);
  });

  it('feeds on MN9, grooms on the grooming neurons and jumps on a giant-fiber spike', () => {
    const f = createWorld().fly;
    expect(chooseBehaviour(f, rates({ mn9R: 40, p9L: 100 }), 0)).toBe('feed');
    expect(chooseBehaviour(f, rates({ abn1L: 20 }), 0)).toBe('groom');
    expect(chooseBehaviour(f, rates({ mn9R: 40 }), 1)).toBe('jump');
    expect(chooseBehaviour(f, rates({}), 0)).toBe('stand');
  });

  it('drives the P9 on the drop side harder, and tastes the drop under the mouth', () => {
    const w = createWorld();
    w.fly.x = 0;
    w.fly.y = 0;
    w.fly.heading = 0;
    w.drop = { x: 5, y: 5, amount: 1 }; // ahead and to the left
    const d = drives(w);
    expect(d.p9L).toBeGreaterThan(d.p9R);
    expect(d.sugar).toBe(0);
    w.drop = { x: 1.4, y: 0, amount: 1 };
    const at = drives(w);
    expect(at.sugar).toBe(CONTROLLER.sugarRate);
    expect(at.p9L + at.p9R).toBe(0);
  });

  it('keeps the fly inside the arena', () => {
    const w = createWorld();
    for (let i = 0; i < 400; i++) stepWorld(w, 50, rates({ p9L: 200, p9R: 200 }));
    expect(Math.hypot(w.fly.x, w.fly.y)).toBeLessThanOrEqual(CONTROLLER.arenaRadius);
  });
});

describe('the legs', () => {
  it('keeps every leg segment at its length', () => {
    const f = createWorld().fly;
    f.speed = 8;
    f.behaviour = 'walk';
    for (let leg = 0; leg < 6; leg++) {
      for (const phase of [0, 0.3, 0.7]) {
        const hip = LEG_HIPS[leg]!;
        const foot = footTarget(f, leg, phase, 0);
        const k = knee(hip, foot, leg % 2 === 0 ? 1 : -1);
        expect(Math.hypot(k[0] - hip[0], k[1] - hip[1], k[2] - hip[2])).toBeCloseTo(FEMUR, 5);
        const reach = Math.hypot(foot[0] - hip[0], foot[1] - hip[1], foot[2] - hip[2]);
        if (reach < FEMUR + TIBIA) {
          expect(Math.hypot(foot[0] - k[0], foot[1] - k[1], foot[2] - k[2])).toBeCloseTo(TIBIA, 4);
        }
      }
    }
  });
});
