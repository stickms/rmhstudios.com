import { describe, expect, it } from 'vitest';
import {
  admit,
  admitJobStart,
  classifyOpenAlex429,
  emptySnapshot,
  estimateRIndex,
  isBudgetRefusal,
  level,
  nextResetMs,
  readRateHeaders,
  remaining,
  reserveLimits,
  type BudgetSnapshot,
} from '../net/budget-policy';
import { fixture, fixtureText } from './fixture';

const NOW = Date.parse('2026-12-13T10:30:00Z');
const MIDNIGHT = Date.parse('2026-12-14T00:00:00Z');
const snap = (over: Partial<BudgetSnapshot> = {}): BudgetSnapshot => ({ ...emptySnapshot(NOW), ...over });

describe('remaining and levels', () => {
  it('takes the lower of the limit less spent and the lowest Remaining seen', () => {
    expect(remaining(snap({ spent: 100 }))).toBe(900);
    expect(remaining(snap({ spent: 100, lowRemaining: 700 }))).toBe(700);
    expect(remaining(snap({ spent: 2000 }))).toBe(0);
  });
  it('maps the share to a level, and an active refusal to resting', () => {
    expect(level(snap({ spent: 400 }), NOW)).toBe('normal');
    expect(level(snap({ spent: 600 }), NOW)).toBe('frugal');
    expect(level(snap({ spent: 800 }), NOW)).toBe('reserve');
    expect(level(snap({ spent: 960 }), NOW)).toBe('resting');
    expect(level(snap({ out: { until: MIDNIGHT, scope: 'paid' } }), NOW)).toBe('resting');
    expect(level(snap({ out: { until: NOW - 1, scope: 'paid' } }), NOW)).toBe('normal');
  });
});

describe('admit', () => {
  it('keeps each lane to its floor', () => {
    expect(admit(snap({ spent: 960 }), 'page', 1, NOW)).toEqual({ ok: false, reason: 'floor', until: MIDNIGHT });
    expect(admit(snap({ spent: 940 }), 'page', 1, NOW).ok).toBe(true);
    expect(admit(snap({ spent: 910 }), 'enrich', 1, NOW).ok).toBe(false);
    expect(admit(snap({ spent: 960 }), 'free', 0, NOW).ok).toBe(true);
  });
  it('caps the search lane by day and by hour', () => {
    expect(admit(snap({ spent: 600 }), 'search', 10, NOW).ok).toBe(false);
    expect(admit(snap({ lane: { free: 0, page: 0, enrich: 0, search: 195, job: 0, cosci: 0 } }), 'search', 10, NOW)).toEqual({ ok: false, reason: 'cap', until: MIDNIGHT });
    expect(admit(snap({ searchThisHour: 45 }), 'search', 10, NOW)).toEqual({ ok: false, reason: 'cap', until: Date.parse('2026-12-13T11:00:00Z') });
    expect(admit(snap({ searchThisHour: 40 }), 'search', 10, NOW).ok).toBe(true);
  });
  it('caps the enrich lane by day and by hour, not only by its floor', () => {
    expect(admit(snap({ lane: { free: 0, page: 0, enrich: 350, search: 0, job: 0, cosci: 0 } }), 'enrich', 1, NOW)).toEqual({ ok: false, reason: 'cap', until: MIDNIGHT });
    expect(admit(snap({ enrichThisHour: 60 }), 'enrich', 1, NOW)).toEqual({ ok: false, reason: 'cap', until: Date.parse('2026-12-13T11:00:00Z') });
    expect(admit(snap({ enrichThisHour: 59 }), 'enrich', 1, NOW).ok).toBe(true);
  });
  it('gives each paid lane the bounds its reservation is checked against atomically', () => {
    expect(reserveLimits('free', 1000)).toEqual({ spentMax: null, laneMax: null, hourMax: null });
    expect(reserveLimits('page', 1000)).toEqual({ spentMax: 950, laneMax: null, hourMax: null });
    expect(reserveLimits('enrich', 1000)).toEqual({ spentMax: 900, laneMax: 350, hourMax: 60 });
    expect(reserveLimits('search', 1000)).toEqual({ spentMax: 500, laneMax: 200, hourMax: 50 });
    expect(reserveLimits('job', 1000)).toEqual({ spentMax: 750, laneMax: 200, hourMax: null });
  });
  it('lets free calls through a paid refusal, and stops everything on a scope-all refusal', () => {
    const paid = snap({ out: { until: MIDNIGHT, scope: 'paid' } });
    expect(admit(paid, 'free', 0, NOW).ok).toBe(true);
    expect(admit(paid, 'job', 0, NOW).ok).toBe(true);
    expect(admit(paid, 'page', 1, NOW)).toEqual({ ok: false, reason: 'out', until: MIDNIGHT });
    expect(admit(snap({ out: { until: MIDNIGHT, scope: 'all' } }), 'free', 0, NOW).ok).toBe(false);
  });
  it('caps free job calls and paid job calls separately', () => {
    expect(admit(snap({ jobFreeCalls: 20_000 }), 'job', 0, NOW).ok).toBe(false);
    expect(admit(snap({ spent: 760 }), 'job', 1, NOW).ok).toBe(false);
    expect(admit(snap({ lane: { free: 0, page: 0, enrich: 0, search: 0, job: 200, cosci: 0 } }), 'job', 1, NOW).ok).toBe(false);
  });
  it('runs the cosci lane above a fifth of the day and within a fifth of it', () => {
    expect(admit(snap({ spent: 810 }), 'cosci', 1, NOW)).toEqual({ ok: false, reason: 'floor', until: MIDNIGHT });
    expect(admit(snap({ spent: 700 }), 'cosci', 1, NOW).ok).toBe(true);
    const spent = snap({ lane: { free: 0, page: 0, enrich: 0, search: 0, job: 0, cosci: 200 } });
    expect(admit(spent, 'cosci', 1, NOW)).toEqual({ ok: false, reason: 'cap', until: MIDNIGHT });
    expect(admit(snap({ out: { until: MIDNIGHT, scope: 'paid' } }), 'cosci', 1, NOW)).toEqual({ ok: false, reason: 'out', until: MIDNIGHT });
    expect(reserveLimits('cosci', 1000)).toEqual({ spentMax: 800, laneMax: 200, hourMax: null });
  });
  it('starts a job only when 30% would remain after it', () => {
    expect(admitJobStart(snap({ spent: 680 }), 22, NOW).ok).toBe(false);
    expect(admitJobStart(snap({ spent: 600 }), 22, NOW).ok).toBe(true);
  });
});

describe('OpenAlex headers and refusals', () => {
  it('reads the rate headers from a recorded answer', () => {
    const recorded = fixture<Record<string, Record<string, string>>>('openalex/_headers.json');
    const h = readRateHeaders(recorded.filterDoi!);
    expect(h.used).toBe(1);
    expect(h.resetSec).toBe(8865);
    expect(h.remaining).toBe(4879177);
  });
  it('classifies a daily_budget 429 as a budget refusal', () => {
    const body = fixtureText('openalex/error-429-daily-budget.json');
    const headers = fixture<{ _headers: Record<string, string> }>('openalex/error-429-daily-budget.json')._headers;
    expect(classifyOpenAlex429(body)).toBe('daily_budget');
    expect(isBudgetRefusal(429, readRateHeaders(headers), body)).toBe(true);
    expect(isBudgetRefusal(429, readRateHeaders({}), '{"reason":"requests_per_second"}')).toBe(false);
    expect(isBudgetRefusal(429, readRateHeaders({ 'X-RateLimit-Remaining': '0', 'X-RateLimit-Credits-Required': '10' }), '')).toBe(true);
  });
  it('finds the reset from the header, else midnight UTC', () => {
    expect(nextResetMs(NOW, 60)).toBe(NOW + 60_000);
    expect(nextResetMs(NOW, null)).toBe(MIDNIGHT);
  });
  it('estimates an r-index run at no more than 22 credits', () => {
    expect(estimateRIndex(0, false)).toBe(1);
    expect(estimateRIndex(450, false)).toBe(3);
    expect(estimateRIndex(100_000, true)).toBe(22);
  });
});
