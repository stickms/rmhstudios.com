import { describe, expect, it } from 'vitest';
import { BATTLEGROUND_STATES, calledCount, marqueeBoxes } from '../marquee';
import type { Race } from '../types';

const race = (id: string, office: Race['office'], state: string, rating: Race['rating']): Race =>
  ({ id, office, state, district: null, rating }) as unknown as Race;

describe('marqueeBoxes', () => {
  it('takes the closest statewide races first and never the House', () => {
    const races = [
      race('WY-G-S-2026', 'senate', 'WY', 'solid-rep'),
      race('PA-G-S-2026', 'senate', 'PA', 'tossup'),
      race('OH-G-G-2026', 'governor', 'OH', 'lean-rep'),
      { ...race('PA-G-H-7', 'house', 'PA', 'tossup'), district: '7' } as Race,
    ];
    const boxes = marqueeBoxes(races, ['senate', 'governor', 'house']);
    expect(boxes.map((b) => b.state)).toEqual(['PA', 'OH', 'WY']);
    expect(boxes[0].pickKey).toBe('PA-G-S');
  });

  it('caps the list', () => {
    const races = Array.from({ length: 20 }, (_, i) => race(`S${i}-G-S-2026`, 'senate', `S${i}`, 'tossup'));
    expect(marqueeBoxes(races, ['senate'], 6)).toHaveLength(6);
  });

  it('falls back to the battleground states in a presidential cycle with no races', () => {
    const boxes = marqueeBoxes(undefined, ['president', 'senate']);
    expect(boxes.map((b) => b.state)).toEqual([...BATTLEGROUND_STATES]);
    expect(boxes.every((b) => b.pickKey === null)).toBe(true);
  });

  it('falls back to the offices themselves in a midterm', () => {
    const boxes = marqueeBoxes([], ['senate', 'house', 'governor']);
    expect(boxes.map((b) => b.office)).toEqual(['senate', 'governor']);
  });
});

describe('calledCount', () => {
  it('counts boxes with a painted call', () => {
    const boxes = marqueeBoxes([race('PA-G-S-2026', 'senate', 'PA', 'tossup'), race('OH-G-S-2026', 'senate', 'OH', 'tossup')], ['senate']);
    expect(calledCount(boxes, { 'PA-G-S': 'DEM' })).toBe(1);
  });
});
