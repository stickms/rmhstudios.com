import { describe, expect, it } from 'vitest';
import { extremeLaps, formatClock, formatStopwatch, lapsFrom, remaining, toMs } from '@/lib/toolbox/countdown';
import { DEFAULT_POMODORO, START_STATE, nextState, phaseMs } from '@/lib/toolbox/pomodoro';
import { PASSAGES, charStates, randomWords, typingResult } from '@/lib/toolbox/typing';
import { decide, flipCoins, randomNumbers, tally } from '@/lib/toolbox/coin';
import { seededWords } from '@/lib/toolbox/random';
import { ageOn, birthdayIn, nextBirthday, todayFrom } from '@/lib/toolbox/age';
import { formatHours, parseTime, shiftMinutes, timecard } from '@/lib/toolbox/timecard';

describe('countdown', () => {
  it('splits the time left into units', () => {
    const r = remaining(1_000_000 + ((2 * 86_400 + 3 * 3600 + 4 * 60 + 5) * 1000 + 999), 1_000_000);
    expect(r).toMatchObject({ days: 2, hours: 3, minutes: 4, seconds: 5, done: false });
    expect(remaining(1000, 1000).done).toBe(true);
    expect(remaining(0, 61_000)).toMatchObject({ done: true, minutes: 1, seconds: 1 });
  });

  it('formats a stopwatch and a countdown clock', () => {
    expect(formatStopwatch(0)).toBe('00:00.0');
    expect(formatStopwatch(61_234)).toBe('01:01.2');
    expect(formatStopwatch(3_723_400)).toBe('1:02:03.4');
    expect(formatClock(0)).toBe('00:00');
    expect(formatClock(1)).toBe('00:01');
    expect(formatClock(90_000)).toBe('01:30');
    expect(formatClock(3_600_000)).toBe('1:00:00');
    expect(toMs(1, 2, 3)).toBe(3_723_000);
  });

  it('turns lap readings into splits and finds the extremes', () => {
    const laps = lapsFrom([1000, 3500, 4000, 7000]);
    expect(laps.map((l) => l.split)).toEqual([1000, 2500, 500, 3000]);
    expect(laps[3]).toMatchObject({ number: 4, total: 7000 });
    expect(extremeLaps(laps)).toEqual({ fastest: 2, slowest: 3 });
    expect(extremeLaps(laps.slice(0, 2))).toBeNull();
  });
});

describe('pomodoro', () => {
  it('runs focus, short break, focus... then a long break after the round count', () => {
    let s = START_STATE;
    const phases: string[] = [];
    for (let i = 0; i < 9; i++) {
      phases.push(s.phase);
      s = nextState(s, DEFAULT_POMODORO);
    }
    expect(phases).toEqual(['focus', 'short', 'focus', 'short', 'focus', 'short', 'focus', 'long', 'focus']);
    expect(s).toMatchObject({ phase: 'short' , completed: 1, total: 5 });
  });

  it('lengths follow the settings', () => {
    expect(phaseMs('focus', DEFAULT_POMODORO)).toBe(25 * 60_000);
    expect(phaseMs('long', { ...DEFAULT_POMODORO, longMinutes: 20 })).toBe(20 * 60_000);
    expect(phaseMs('short', { ...DEFAULT_POMODORO, shortMinutes: 0 })).toBe(60_000);
  });
});

describe('typing', () => {
  it('scores speed and accuracy', () => {
    const r = typingResult('hello world', 'hello wurld', 12_000);
    expect(r).toMatchObject({ correct: 10, errors: 1, typed: 11 });
    expect(r.accuracy).toBeCloseTo(90.9, 1);
    expect(r.wpm).toBeCloseTo(10 / 5 / 0.2, 6);
    expect(r.rawWpm).toBeCloseTo(11 / 5 / 0.2, 6);
    expect(typingResult('abc', '', 1000).accuracy).toBe(100);
  });

  it('states each character', () => {
    expect(charStates('abcd', 'axb')).toEqual(['correct', 'wrong', 'wrong', 'pending'].map((s, i) => (i === 3 ? 'current' : s)));
    expect(charStates('ab', '')).toEqual(['current', 'pending']);
  });

  it('has passages and random words', () => {
    expect(PASSAGES.length).toBeGreaterThan(3);
    expect(PASSAGES.every((p) => p.length > 60)).toBe(true);
    expect(randomWords(5, () => 0)).toBe('the the the the the');
    expect(randomWords(8, Math.random).split(' ')).toHaveLength(8);
  });
});

describe('coin', () => {
  const source = (words: number[]) => {
    let i = 0;
    return () => words[i++ % words.length] as number;
  };

  it('flips and tallies', () => {
    const flips = flipCoins(6, source([0, 1, 1, 1, 0, 1]));
    expect(flips).toEqual(['heads', 'tails', 'tails', 'tails', 'heads', 'tails']);
    expect(tally(flips)).toEqual({ heads: 2, tails: 4, longestRun: 3 });
    expect(flipCoins(0)).toHaveLength(1);
    expect(flipCoins(5000)).toHaveLength(1000);
  });

  it('is fair over many flips', () => {
    const { heads } = tally(flipCoins(1000));
    expect(heads).toBeGreaterThan(400);
    expect(heads).toBeLessThan(600);
  });

  it('answers yes, no or maybe', () => {
    expect(decide(false, source([0]))).toBe('yes');
    expect(decide(false, source([1]))).toBe('no');
    expect(decide(true, source([2]))).toBe('maybe');
  });

  it('draws numbers in range, with or without repeats', () => {
    const r = randomNumbers(1, 6, 100, false);
    expect(r.ok && r.numbers.every((n) => n >= 1 && n <= 6)).toBe(true);
    const u = randomNumbers(1, 10, 10, true, seededWords(5));
    expect(u.ok && [...u.numbers].sort((a, b) => a - b)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect(randomNumbers(5, 1, 1, false)).toEqual({ ok: false, reason: 'range' });
    expect(randomNumbers(1, 3, 0, false)).toEqual({ ok: false, reason: 'count' });
    expect(randomNumbers(1, 3, 4, true)).toEqual({ ok: false, reason: 'unique' });
    expect(randomNumbers(-3, -3, 2, false)).toEqual({ ok: true, numbers: [-3, -3] });
  });
});

describe('age', () => {
  const d = (year: number, month: number, day: number) => ({ year, month, day });

  it('counts years, months and days', () => {
    const a = ageOn(d(1990, 5, 15), d(2026, 11, 20))!;
    expect(a).toMatchObject({ years: 36, months: 6, days: 5, bornWeekday: 2, totalMonths: 438 });
    expect(a.totalDays).toBe(13_338);
    expect(ageOn(d(2000, 1, 31), d(2000, 3, 1))).toMatchObject({ years: 0, months: 1, days: 1 });
    expect(ageOn(d(2026, 1, 2), d(2026, 1, 1))).toBeNull();
    expect(ageOn(d(2000, 6, 1), d(2000, 6, 1))).toMatchObject({ years: 0, totalDays: 0 });
  });

  it('finds the next birthday, including 29 February', () => {
    expect(nextBirthday(d(1990, 12, 25), d(2026, 12, 1))).toMatchObject({ date: d(2026, 12, 25), inDays: 24, turning: 36 });
    expect(nextBirthday(d(1990, 12, 1), d(2026, 12, 1))).toMatchObject({ inDays: 0, turning: 36 });
    expect(nextBirthday(d(1990, 3, 1), d(2026, 12, 1))).toMatchObject({ date: d(2027, 3, 1), turning: 37 });
    expect(birthdayIn(d(2000, 2, 29), 2027)).toEqual(d(2027, 3, 1));
    expect(birthdayIn(d(2000, 2, 29), 2028)).toEqual(d(2028, 2, 29));
  });

  it('reads today in a time zone', () => {
    const utcMidnight = Date.UTC(2026, 11, 1, 0, 30);
    expect(todayFrom(utcMidnight, 0)).toEqual(d(2026, 12, 1));
    expect(todayFrom(utcMidnight, -60)).toEqual(d(2026, 11, 30));
    expect(todayFrom(utcMidnight, 14 * 60)).toEqual(d(2026, 12, 1));
  });
});

describe('timecard', () => {
  it('parses times and measures shifts, including overnight and breaks', () => {
    expect(parseTime('9:05')).toBe(545);
    expect(parseTime('24:00')).toBeNull();
    expect(parseTime('9')).toBeNull();
    expect(shiftMinutes({ start: '09:00', end: '17:30', breakMinutes: 30 })).toBe(480);
    expect(shiftMinutes({ start: '22:00', end: '06:00', breakMinutes: 0 })).toBe(480);
    expect(shiftMinutes({ start: '09:00', end: '09:20', breakMinutes: 60 })).toBe(0);
    expect(shiftMinutes({ start: '', end: '10:00', breakMinutes: 0 })).toBeNull();
  });

  it('totals hours and pays overtime past the weekly limit', () => {
    const shifts = Array.from({ length: 5 }, () => ({ start: '08:00', end: '17:00', breakMinutes: 60 }));
    shifts.push({ start: '08:00', end: '12:00', breakMinutes: 0 });
    const r = timecard(shifts, { hourlyRate: 20, overtimeAfterHours: 40, overtimeMultiplier: 1.5 });
    expect(r.totalMinutes).toBe(44 * 60);
    expect(r).toMatchObject({ regularMinutes: 2400, overtimeMinutes: 240 });
    expect(r.pay).toBeCloseTo(40 * 20 + 4 * 20 * 1.5);
    expect(timecard(shifts, { hourlyRate: 10, overtimeAfterHours: 0, overtimeMultiplier: 2 }).pay).toBeCloseTo(440);
    expect(timecard([{ start: '', end: '', breakMinutes: 0 }], { hourlyRate: 10, overtimeAfterHours: 0, overtimeMultiplier: 1 }).perShift).toEqual([null]);
    expect(formatHours(450)).toBe('7:30');
  });
});
