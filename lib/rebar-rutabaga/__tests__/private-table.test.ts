import { describe, expect, it } from 'vitest';
import { DINING, placesFor } from '../dining';
import { COURSES } from '../menu';
import { MENU_PRICE_SEK } from '../prices';
import { depositShare, menuCard, seatingPlan } from '../private-table';

describe('menuCard', () => {
  it('prints the card for eight: 72 plates, 64 pours, two rounds from the pass', () => {
    const c = menuCard(8);
    expect(c.courses).toBe(COURSES.length);
    expect(c.plates).toBe(72);
    expect(c.pours).toBe(64);
    expect(c.rounds).toBe(2);
    expect(c.total).toBe(8 * MENU_PRICE_SEK);
    expect(c.withWine).toBe(8 * 2400);
    expect(c.withJuice).toBe(8 * 2100);
  });

  it('needs six rounds for the full hall of twenty-two', () => {
    expect(menuCard(22).rounds).toBe(6);
    expect(menuCard(6).rounds).toBe(2);
  });
});

describe('seatingPlan', () => {
  it('splits the long table into two sides that add up, with a candle for every two', () => {
    for (let n = DINING.patterns.min; n <= DINING.patterns.max; n++) {
      const p = seatingPlan('patterns', n);
      if (p.mode !== 'patterns') throw new Error('mode');
      expect(p.north + p.south).toBe(n);
      expect(p.north - p.south).toBeGreaterThanOrEqual(0);
      expect(p.north - p.south).toBeLessThanOrEqual(1);
      expect(p.candles).toBe(Math.ceil(n / 2));
    }
  });

  it('agrees with the drawing in the hall, table by table', () => {
    for (let n = DINING.hall.min; n <= DINING.hall.max; n++) {
      const p = seatingPlan('hall', n);
      if (p.mode !== 'hall') throw new Error('mode');
      expect(p.perTable.reduce((a, b) => a + b, 0)).toBe(n);
      expect(p.spare).toBe(22 - n);
      expect(placesFor('hall', n)).toHaveLength(n);
    }
    const full = seatingPlan('hall', 22);
    if (full.mode !== 'hall') throw new Error('mode');
    expect(full.perTable).toEqual([4, 4, 3, 4, 4, 3]);
    expect(full.tables).toBe(6);
  });
});

describe('depositShare', () => {
  it('is 500 of 1,450 kronor, about a third', () => {
    expect(depositShare()).toBe(34);
  });
});
