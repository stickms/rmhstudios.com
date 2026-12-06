import { describe, expect, it } from 'vitest';
import { mulberry32 } from '@/lib/core/rng';
import {
  applyImpulse,
  collide,
  DEFAULT_WORLD,
  integrateRotation,
  isAsleep,
  makeBody,
  MAX_SPEED,
  motion,
  scatter,
  shove,
  step,
  throwVelocity,
  wakeAll,
} from '../webgl/momentum-math';
import type { WorldOptions } from '../webgl/momentum-math';

const free: WorldOptions = { ...DEFAULT_WORLD, tether: 0, drag: 0, spinDrag: 0, gravity: { x: 0, y: 0, z: 0 }, bounds: { x: 100, y: 100, z: 100 } };

const momentum = (bs: ReturnType<typeof makeBody>[]) =>
  bs.reduce((acc, b) => [acc[0]! + b.m * b.vx, acc[1]! + b.m * b.vy, acc[2]! + b.m * b.vz], [0, 0, 0]);

describe('momentum integration', () => {
  it('moves a free body in a straight line at constant speed', () => {
    const b = makeBody(0, 0, 0, 0.5);
    b.vx = 2;
    b.vy = -1;
    step([b], 0.05, free);
    expect(b.x).toBeCloseTo(0.1, 9);
    expect(b.y).toBeCloseTo(-0.05, 9);
    expect(b.vx).toBe(2);
  });

  it('falls under gravity like s = g t^2 / 2 (semi-implicit, within a substep)', () => {
    const b = makeBody(0, 0, 0, 0.5);
    const w = { ...free, gravity: { x: 0, y: -10, z: 0 } };
    for (let i = 0; i < 20; i++) step([b], 0.05, w);
    // 1 s of fall: exact is 5; semi-implicit Euler at 1/120 overshoots by g*t*h/2.
    expect(b.y).toBeCloseTo(-5 - 10 * 1 * (1 / 120) * 0.5, 3);
    expect(b.vy).toBeCloseTo(-10, 6);
  });

  it('drag bleeds speed at the same rate whatever the frame rate', () => {
    const a = makeBody(0, 0, 0, 0.5);
    const c = makeBody(0, 0, 0, 0.5);
    a.vx = c.vx = 5;
    const w = { ...free, drag: 1.5 };
    for (let i = 0; i < 60; i++) step([a], 1 / 60, w);
    for (let i = 0; i < 20; i++) step([c], 0.05, w);
    expect(a.vx).toBeCloseTo(5 * Math.exp(-1.5), 3);
    expect(c.vx).toBeCloseTo(a.vx, 3);
  });

  it('a tether brings a displaced body home and it comes to rest', () => {
    const b = makeBody(1, 0, 0, 0.3);
    b.x = 2.5;
    const w = { ...DEFAULT_WORLD, bounds: { x: 10, y: 10, z: 10 } };
    let e = Infinity;
    for (let i = 0; i < 600; i++) e = step([b], 1 / 60, w);
    expect(Math.abs(b.x - 1)).toBeLessThan(0.035); // asleep within a hair of home
    expect(e).toBeLessThan(1e-4);
  });

  it('clamps a huge time step so a stalled tab cannot fling everything', () => {
    const b = makeBody(0, 0, 0, 0.5);
    b.vx = 1;
    step([b], 10, free);
    expect(b.x).toBeCloseTo(0.05, 9);
  });

  it('keeps the orientation a unit quaternion and turns at the angular velocity', () => {
    const b = makeBody(0, 0, 0, 1);
    b.wz = Math.PI; // half a turn per second
    for (let i = 0; i < 1000; i++) integrateRotation(b, 0.001);
    expect(Math.hypot(b.qx, b.qy, b.qz, b.qw)).toBeCloseTo(1, 12);
    // After 1 s about z by pi: q = (0, 0, sin(pi/2), cos(pi/2)) = (0, 0, 1, 0)
    expect(Math.abs(b.qz)).toBeCloseTo(1, 3);
    expect(b.qw).toBeCloseTo(0, 2);
  });
});

describe('impulses', () => {
  it('a central impulse only pushes', () => {
    const b = makeBody(0, 0, 0, 1, 2);
    applyImpulse(b, 4, 0, 0);
    expect(b.vx).toBe(2);
    expect(b.wx).toBe(0);
    expect(b.wy).toBe(0);
    expect(b.wz).toBe(0);
  });

  it('an off-centre impulse also spins, by r x J / I', () => {
    const b = makeBody(0, 0, 0, 1, 1);
    applyImpulse(b, 1, 0, 0, 0, 1, 0); // strike the top, pushing +x: spins about -z
    expect(b.vx).toBe(1);
    expect(b.wz).toBeCloseTo(-1 / 0.4, 9);
  });
});

describe('collisions', () => {
  it('separates overlapping spheres and conserves momentum', () => {
    const a = makeBody(0, 0, 0, 1, 1);
    const b = makeBody(1.5, 0, 0, 1, 3);
    a.vx = 4;
    b.vx = -1;
    const before = momentum([a, b]);
    expect(collide(a, b, 0.5, 0)).toBe(true);
    expect(b.x - a.x).toBeCloseTo(2, 9);
    const after = momentum([a, b]);
    for (let i = 0; i < 3; i++) expect(after[i]).toBeCloseTo(before[i]!, 9);
  });

  it('a perfectly elastic head-on hit between equal masses swaps their speeds', () => {
    const a = makeBody(0, 0, 0, 1, 1);
    const b = makeBody(1.99, 0, 0, 1, 1);
    a.vx = 3;
    collide(a, b, 1, 0);
    expect(a.vx).toBeCloseTo(0, 9);
    expect(b.vx).toBeCloseTo(3, 9);
  });

  it('restitution sets the separation speed', () => {
    const a = makeBody(0, 0, 0, 1, 1);
    const b = makeBody(1.9, 0, 0, 1, 1);
    a.vx = 2;
    b.vx = -2;
    collide(a, b, 0.25, 0);
    expect(b.vx - a.vx).toBeCloseTo(0.25 * 4, 9);
  });

  it('leaves separating or distant bodies alone', () => {
    const a = makeBody(0, 0, 0, 1, 1);
    const b = makeBody(3, 0, 0, 1, 1);
    expect(collide(a, b, 1, 0)).toBe(false);
    const c = makeBody(1.9, 0, 0, 1, 1);
    c.vx = 5;
    collide(a, c, 1, 0);
    expect(c.vx).toBe(5);
  });

  it('turns a glancing blow into spin with friction', () => {
    const a = makeBody(0, 0, 0, 1, 1);
    const b = makeBody(1.9, 0.3, 0, 1, 1);
    a.vx = 2;
    a.vy = 3;
    collide(a, b, 0.5, 0.5);
    expect(Math.abs(a.wz) + Math.abs(b.wz)).toBeGreaterThan(0);
  });

  it('pulls coincident bodies apart', () => {
    const a = makeBody(0, 0, 0, 1, 1);
    const b = makeBody(0, 0, 0, 1, 1);
    collide(a, b, 0.5, 0);
    expect(Math.abs(b.x - a.x)).toBeCloseTo(2, 9);
  });

  it('bounces off the walls with restitution and stays inside', () => {
    const b = makeBody(0, 0, 0, 0.5);
    b.vx = 10;
    const w = { ...free, restitution: 0.5, bounds: { x: 1, y: 1, z: 1 } };
    for (let i = 0; i < 10; i++) step([b], 0.05, w);
    expect(b.x).toBeLessThanOrEqual(0.5 + 1e-9);
    expect(b.x).toBeGreaterThanOrEqual(-0.5 - 1e-9);
    expect(Math.abs(b.vx)).toBeLessThan(10);
  });

  it('a stack of bodies under gravity settles without interpenetrating', () => {
    const rand = mulberry32(3);
    const bodies = Array.from({ length: 8 }, () => makeBody((rand() - 0.5) * 3, rand() * 3, 0, 0.4));
    const w = { ...DEFAULT_WORLD, tether: 0, gravity: { x: 0, y: -19.6, z: 0 }, bounds: { x: 2, y: 3, z: 0.5 } };
    for (let i = 0; i < 600; i++) step(bodies, 1 / 60, w);
    for (let i = 0; i < bodies.length; i++) {
      for (let j = i + 1; j < bodies.length; j++) {
        const d = Math.hypot(bodies[i]!.x - bodies[j]!.x, bodies[i]!.y - bodies[j]!.y, bodies[i]!.z - bodies[j]!.z);
        expect(d).toBeGreaterThan(0.8 * 0.9);
      }
      expect(bodies[i]!.y).toBeGreaterThanOrEqual(-3 + 0.4 - 1e-6);
    }
    // Most of the pile is asleep; what is left awake is barely creeping.
    expect(bodies.filter(isAsleep).length).toBeGreaterThanOrEqual(5);
    expect(motion(bodies)).toBeLessThan(1);
  });

  it('a body left alone falls asleep and a hard hit wakes it', () => {
    const b = makeBody(0, 0, 0, 0.5);
    const w = { ...DEFAULT_WORLD, bounds: { x: 10, y: 10, z: 10 } };
    for (let i = 0; i < 120; i++) step([b], 1 / 60, w);
    expect(isAsleep(b)).toBe(true);
    expect(motion([b])).toBe(0);
    const c = makeBody(-2, 0, 0, 0.5);
    c.vx = 20;
    for (let i = 0; i < 10; i++) step([b, c], 1 / 60, w);
    expect(isAsleep(b)).toBe(false);
    expect(b.x).toBeGreaterThan(0);
    wakeAll([b, c]);
    expect(b.idle).toBe(0);
  });

  it('the pointer shoves what it meets and is not moved itself', () => {
    const b = makeBody(0.3, 0, 0, 0.5, 1);
    const p = { active: true, x: 0, y: 0, z: 0, vx: 4, vy: 0, vz: 0, r: 0.35 };
    expect(shove(b, p, 0.5)).toBe(true);
    expect(b.x).toBeCloseTo(0.85, 9);
    expect(b.vx).toBeGreaterThan(0);
    expect(p.x).toBe(0);
  });
});

describe('throws and layout', () => {
  it('throws at the hand speed over the last samples, capped', () => {
    const v = throwVelocity(
      [
        { t: 0.9, x: 0, y: 0, z: 0 },
        { t: 0.95, x: 0.5, y: 0, z: 0 },
        { t: 1.0, x: 1, y: 0.5, z: 0 },
      ],
      1.0,
    );
    expect(v.x).toBeCloseTo(10, 6);
    expect(v.y).toBeCloseTo(10, 6);
    const fast = throwVelocity(
      [
        { t: 0.99, x: 0, y: 0, z: 0 },
        { t: 1, x: 10, y: 0, z: 0 },
      ],
      1,
    );
    expect(Math.hypot(fast.x, fast.y, fast.z)).toBeCloseTo(MAX_SPEED, 6);
  });

  it('a hand that stopped before letting go throws nothing', () => {
    expect(
      throwVelocity(
        [
          { t: 0, x: 0, y: 0, z: 0 },
          { t: 0.05, x: 1, y: 0, z: 0 },
        ],
        1,
      ),
    ).toEqual({ x: 0, y: 0, z: 0 });
  });

  it('scatters bodies inside the box without overlaps, the same way for the same seed', () => {
    const radii = [0.5, 0.6, 0.4, 0.7, 0.5];
    const bounds = { x: 5, y: 3, z: 1.5 };
    const a = scatter(radii, bounds, mulberry32(7));
    const b = scatter(radii, bounds, mulberry32(7));
    expect(a).toEqual(b);
    a.forEach((p, i) => {
      expect(Math.abs(p.x)).toBeLessThanOrEqual(bounds.x - radii[i]! + 1e-9);
      expect(Math.abs(p.y)).toBeLessThanOrEqual(bounds.y - radii[i]! + 1e-9);
      for (let j = 0; j < i; j++) {
        expect(Math.hypot(p.x - a[j]!.x, p.y - a[j]!.y, p.z - a[j]!.z)).toBeGreaterThanOrEqual(radii[i]! + radii[j]! - 1e-9);
      }
    });
  });
});
