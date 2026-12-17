/**
 * The reservation book's almanac: Svenska Akademien's name days, each night's moon, ISO weeks and Arla's Swedish
 * produce calendar (lib/rebar-rutabaga/reservations-almanac.ts, reservations-namnsdag.ts).
 */
import { describe, expect, it } from 'vitest';
import { nameDay } from '../reservations-namnsdag';
import { PRODUCE_BY_MONTH, PRODUCE_SV, isoWeek, moonShape, nightMoon, produceIn, weekProduce, weeksOf } from '../reservations-almanac';

describe('nameDay', () => {
  it('reads known days of the almanac', () => {
    expect(nameDay('2027-02-03')).toEqual({ names: ['Disa', 'Hjördis'], feast: null });
    expect(nameDay('2026-12-17').names).toEqual(['Stig']);
    expect(nameDay('2027-02-28').names).toEqual(['Maria', 'Maja']);
    expect(nameDay('2027-01-09').names).toEqual(['Gunnar', 'Gunder']);
    expect(nameDay('2027-02-24').names).toEqual(['Mattias', 'Mats']);
  });

  it('separates feasts from names', () => {
    expect(nameDay('2027-06-24')).toEqual({ names: [], feast: 'Johannes Döparens dag' });
    expect(nameDay('2027-01-06')).toEqual({ names: ['Kasper', 'Melker', 'Baltsar'], feast: 'Trettondedag jul' });
    expect(nameDay('2028-02-29')).toEqual({ names: [], feast: 'Skottdagen' });
  });

  it('adds the six names of 2027 from that year', () => {
    expect(nameDay('2026-01-24').names).toEqual(['Erika']);
    expect(nameDay('2027-01-24').names).toEqual(['Erika', 'Eira']);
    expect(nameDay('2027-06-05').names).toEqual(['Bo', 'Mio']);
    expect(nameDay('2027-12-19').names).toContain('Zackarias');
  });

  it('has a day for every date of a leap year', () => {
    for (let t = Date.UTC(2028, 0, 1); t < Date.UTC(2029, 0, 1); t += 86_400_000) {
      const d = nameDay(new Date(t).toISOString().slice(0, 10));
      expect(d.names.length + (d.feast ? 1 : 0)).toBeGreaterThan(0);
    }
  });
});

describe('nightMoon', () => {
  // Full moon 20 February 2027 at 23:23 UTC, new moon 6 February 2027 at 15:56 UTC (moongiant.com, read 2026-12-17).
  it('names the phases around a lunation', () => {
    expect(nightMoon('2027-02-20').phase).toBe('full');
    expect(nightMoon('2027-02-06').phase).toBe('new');
    expect(nightMoon('2027-02-10')).toMatchObject({ phase: 'waxing-crescent', waxing: true });
    expect(nightMoon('2027-02-26')).toMatchObject({ waxing: false });
  });

  it('draws the lit part on the right while waxing and on the left while waning', () => {
    const xs = (d: string) => [...d.matchAll(/[ML]([\d.]+) /g)].map((m) => Number(m[1]));
    const wax = xs(moonShape({ lit: 30, waxing: true, seed: 1 }).light);
    const wane = xs(moonShape({ lit: 30, waxing: false, seed: 1 }).light);
    expect(Math.max(...wax)).toBeGreaterThan(30);
    expect(Math.min(...wane)).toBeLessThan(10);
    expect(moonShape({ lit: 50, waxing: true, seed: 2 }).disc).not.toMatch(/[ACQSTacqst]/);
  });
});

describe('weeks and produce', () => {
  it('numbers ISO weeks', () => {
    expect(isoWeek('2027-02-03')).toMatchObject({ year: 2027, week: 5 });
    expect(isoWeek('2027-01-01')).toMatchObject({ year: 2026, week: 53 });
    expect(isoWeek('2026-12-17')).toMatchObject({ year: 2026, week: 51 });
  });

  it('groups service nights into weeks', () => {
    const w = weeksOf(['2027-02-03', '2027-02-04', '2027-02-05', '2027-02-06', '2027-02-10']);
    expect(w).toHaveLength(2);
    expect(w[0]).toMatchObject({ week: 5, month: '2027-02', nights: ['2027-02-03', '2027-02-04', '2027-02-05', '2027-02-06'] });
  });

  it('reads Arla’s calendar for the month, and the turn into the next', () => {
    expect(produceIn('2027-02').map((p) => PRODUCE_SV[p])).toContain('kålrot');
    expect(produceIn('2027-04').map((p) => PRODUCE_SV[p])).toContain('sparris');
    expect(PRODUCE_BY_MONTH).toHaveLength(12);
    const last = weekProduce({ year: 2027, week: 9, month: '2027-02', nights: ['2027-02-27'] }, true);
    expect(last.arriving).toContain('gurka');
    expect(last.leaving).toContain('brysselkal');
    expect(last.inSeason).toContain(last.pick);
  });
});
