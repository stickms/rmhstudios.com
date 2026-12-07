import { describe, expect, it } from 'vitest';
import { MIN_BAR, tapeFor, winnersByColumn } from '@/lib/homes/compare-sheet';
import type { ComparisonModel, CompareRow } from '@/lib/homes/compare';

const money = (...v: number[]): CompareRow => ({ key: 'price', cells: v.map((value) => ({ kind: 'money', value })) });

describe('the tape rows', () => {
  it('norms the bars from 12% to 100% and marks the lowest price', () => {
    const t = tapeFor(money(1000, 1500, 2000))!;
    expect(t.pct).toEqual([MIN_BAR, 56, 100]);
    expect(t.best).toEqual([true, false, false]);
    expect(t.better).toBe('low');
  });
  it('marks the highest square footage and every tied best', () => {
    const t = tapeFor({ key: 'sqft', cells: [{ kind: 'number', value: 900 }, { kind: 'number', value: 900 }, { kind: 'number', value: 700 }] })!;
    expect(t.best).toEqual([true, true, false]);
  });
  it('marks nothing when every home is the same or only one has a value', () => {
    expect(tapeFor(money(900, 900))!.best).toEqual([false, false]);
    const one = tapeFor({ key: 'price', cells: [{ kind: 'money', value: 5 }, { kind: 'none' }] })!;
    expect(one.best).toEqual([false, false]);
    expect(one.pct).toEqual([100, null]);
  });
  it('leaves text rows without a tape', () => {
    expect(tapeFor({ key: 'pets', cells: [{ kind: 'yesno', value: true }] })).toBeNull();
  });
  it('lists the traits each column wins', () => {
    const model = {
      columns: [{ id: 'a' }, { id: 'b' }],
      rows: [money(1000, 1500), { key: 'sqft', cells: [{ kind: 'number', value: 500 }, { kind: 'number', value: 800 }] }],
      amenities: [],
    } as unknown as ComparisonModel;
    expect(winnersByColumn(model)).toEqual([['cheapest'], ['largest']]);
  });
});
