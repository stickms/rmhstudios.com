import { beforeEach, describe, expect, it, vi } from 'vitest';

// The ledger logs one JSON line per warning; this spy reads each back as the object that was logged.
const warn = { mock: { calls: [] as unknown[][] } };
const parseWarn = (line: unknown): unknown => (typeof line === 'string' ? (JSON.parse(line) as unknown) : line);

import {
  admitOpenAlex,
  budgetLevel,
  budgetSnapshot,
  noteOpenAlexResponse,
  releaseOpenAlex,
  repricedKind,
  reserveOpenAlex,
  resetBudgetForTests,
} from '../net/budget.server';
import { SourceError } from '../net/http.server';
import { fixtureText } from './fixture';

const headers = (h: Record<string, string>) => new Headers(h);

beforeEach(() => {
  resetBudgetForTests();
  warn.mock.calls = [];
  vi.spyOn(console, 'warn').mockImplementation((line: unknown) => {
    warn.mock.calls.push([parseWarn(line)]);
  });
});

describe('the OpenAlex ledger (no Redis: this process)', () => {
  it('adds the credits each answer says it used, by lane', async () => {
    await noteOpenAlexResponse('enrich', 'batch', 1, 200, headers({ 'x-ratelimit-credits-used': '1' }), '{}');
    await noteOpenAlexResponse('search', 'search', 10, 200, headers({}), '{}');
    const s = await budgetSnapshot();
    expect(s.spent).toBe(11);
    expect(s.lane.enrich).toBe(1);
    expect(s.lane.search).toBe(10);
    expect(s.searchThisHour).toBe(10);
  });
  it('keeps the lowest Remaining seen and the limit named', async () => {
    await noteOpenAlexResponse('page', 'list', 1, 200, headers({ 'x-ratelimit-remaining': '700', 'x-ratelimit-limit': '1000' }), '{}');
    await noteOpenAlexResponse('page', 'list', 1, 200, headers({ 'x-ratelimit-remaining': '950' }), '{}');
    const s = await budgetSnapshot();
    expect(s.lowRemaining).toBe(700);
    expect(s.limit).toBe(1000);
  });
  it('closes paid lanes on a daily_budget refusal, and every lane when a free call was refused', async () => {
    const body = fixtureText('openalex/error-429-daily-budget.json');
    await noteOpenAlexResponse('page', 'list', 1, 429, headers({ 'x-ratelimit-reset': '600' }), body);
    expect((await budgetSnapshot()).out?.scope).toBe('paid');
    await expect(admitOpenAlex('page', 1)).rejects.toMatchObject({ kind: 'budget' });
    await expect(admitOpenAlex('free', 0)).resolves.toBeUndefined();
    expect((await budgetLevel()).level).toBe('resting');
    expect(warn.mock.calls).toContainEqual([expect.objectContaining({ event: 'openalex_daily_budget' })]);

    await noteOpenAlexResponse('free', 'single', 0, 429, headers({ 'x-ratelimit-reset': '600' }), body);
    expect((await budgetSnapshot()).out?.scope).toBe('all');
    const err = await admitOpenAlex('free', 0).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SourceError);
    expect((err as SourceError).until).toBeGreaterThan(Date.now());
  });
  it('re-prices a free kind that starts to cost credits, and logs it once a day', async () => {
    await noteOpenAlexResponse('free', 'autocomplete', 0, 200, headers({ 'x-ratelimit-credits-used': '1' }), '{}');
    await noteOpenAlexResponse('free', 'autocomplete', 0, 200, headers({ 'x-ratelimit-credits-used': '1' }), '{}');
    expect(await repricedKind('autocomplete')).toBe(1);
    expect(await repricedKind('single')).toBeNull();
    expect(warn.mock.calls.filter(([e]) => (e as { event: string }).event === 'openalex_free_kind_charged')).toHaveLength(1);
  });
  it('refuses a lane below its floor with the reset time', async () => {
    await noteOpenAlexResponse('page', 'list', 1, 200, headers({ 'x-ratelimit-remaining': '40', 'x-ratelimit-limit': '1000' }), '{}');
    const err = await admitOpenAlex('enrich', 1).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SourceError);
    expect((err as SourceError).kind).toBe('budget');
    expect((await budgetLevel()).level).toBe('resting');
  });
  it('re-prices only a kind meant to be free, and clears the price on a free answer', async () => {
    // A list answering with credits is just a paid call: it never re-prices anything.
    await noteOpenAlexResponse('free', 'list', 0, 200, headers({ 'x-ratelimit-credits-used': '10' }), '{}');
    expect(await repricedKind('list')).toBeNull();
    await noteOpenAlexResponse('free', 'single', 0, 200, headers({ 'x-ratelimit-credits-used': '1' }), '{}');
    expect(await repricedKind('single')).toBe(1);
    await noteOpenAlexResponse('enrich', 'single', 1, 200, headers({ 'x-ratelimit-credits-used': '0' }), '{}');
    expect(await repricedKind('single')).toBeNull();
  });
});

describe('reservations (no Redis: this process)', () => {
  it('counts calls in flight, so a burst cannot pass a cap together', async () => {
    const tries = await Promise.allSettled(Array.from({ length: 20 }, () => reserveOpenAlex('search', 10)));
    // The search lane's hour share is 5% of 1,000 credits: five searches, however many arrive at once.
    expect(tries.filter((t) => t.status === 'fulfilled')).toHaveLength(5);
    const refused = tries.find((t) => t.status === 'rejected') as PromiseRejectedResult;
    expect(refused.reason).toMatchObject({ kind: 'budget' });
    expect((await budgetSnapshot()).lane.search).toBe(50);
  });
  it('caps the enrich lane by the hour as well as by the floor', async () => {
    const tries = await Promise.allSettled(Array.from({ length: 70 }, () => reserveOpenAlex('enrich', 1)));
    expect(tries.filter((t) => t.status === 'fulfilled')).toHaveLength(60);
  });
  it('corrects a reservation by the credits used, and refunds one never answered or not charged', async () => {
    const a = await reserveOpenAlex('enrich', 1);
    await noteOpenAlexResponse('enrich', 'batch', 1, 200, headers({ 'x-ratelimit-credits-used': '3' }), '{}', a);
    expect((await budgetSnapshot()).spent).toBe(3);
    const b = await reserveOpenAlex('search', 10);
    releaseOpenAlex(b);
    releaseOpenAlex(b);
    expect((await budgetSnapshot()).spent).toBe(3);
    const c = await reserveOpenAlex('page', 1);
    await noteOpenAlexResponse('page', 'list', 1, 503, headers({}), '', c);
    const s = await budgetSnapshot();
    expect(s.spent).toBe(3);
    expect(s.lane.search).toBe(0);
  });
  it('reserves nothing for a free call', async () => {
    const r = await reserveOpenAlex('free', 0);
    expect(r.settled).toBe(true);
    expect((await budgetSnapshot()).spent).toBe(0);
  });
});

