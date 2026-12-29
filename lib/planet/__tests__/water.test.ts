import { describe, expect, it } from 'vitest';
import { POINTS, Skin, aim, drop, settle, spring } from '../water';
import { DROPS, FRAGMENT } from '../shader';
import { SIDEBAR_NAV, SIDEBAR_PINNABLE } from '@/lib/sidebar-nav';

const FRAME = 1 / 60;

describe('a drop', () => {
  it('comes to rest where it was sent, so the loop can stop', () => {
    const d = drop();
    aim(d, 200, 100, 20);
    let busy = Infinity;
    let frames = 0;
    for (; busy > 1 && frames < 600; frames++) for (let i = 0; i < 2; i++) busy = spring(d, FRAME / 2, 150, 15);
    expect(frames).toBeLessThan(120);
    expect([d.x, d.y, d.r].map(Math.round)).toEqual([200, 100, 20]);
  });

  it('holds still once put in place', () => {
    const d = drop();
    aim(d, 5, 6, 7);
    settle(d);
    expect(spring(d, FRAME, 150, 15)).toBe(0);
  });

  it('stays finite on the longest step the loop takes', () => {
    const d = drop();
    aim(d, 1000, 0, 300);
    for (let i = 0; i < 400; i++) spring(d, 0.033 / 2, 200, 26);
    expect(d.x).toBeCloseTo(1000, 0);
  });
});

describe('the skin', () => {
  it('carries a splash along itself and settles flat', () => {
    const skin = new Skin();
    skin.splash(0.5, 400);
    let far = 0;
    let frames = 0;
    let busy = Infinity;
    for (; busy > 20 && frames < 900; frames++) {
      for (let i = 0; i < 2; i++) busy = skin.step(FRAME / 2);
      far = Math.max(far, Math.abs(skin.at(0.3)));
    }
    expect(far).toBeGreaterThan(0.05);
    expect(frames).toBeLessThan(420);
    expect(Math.max(...skin.height.map(Math.abs))).toBeLessThan(0.5);
  });

  it('swells toward a hand held to it, and stays finite', () => {
    const skin = new Skin();
    for (let i = 0; i < 300; i++) skin.step(0.033 / 2, (s) => 420 * Math.exp(-(((s - 0.5) * 12) ** 2)));
    expect(skin.at(0.5)).toBeGreaterThan(2);
    expect(skin.at(0.5)).toBeLessThan(40);
    expect(skin.height).toHaveLength(POINTS);
  });
});

it('the shader has room for every place, the ones a viewer pins and "More"', () => {
  expect(DROPS).toBeGreaterThanOrEqual(SIDEBAR_NAV.length + SIDEBAR_PINNABLE.length + 1);
  expect(FRAGMENT).toContain(String(DROPS));
});
