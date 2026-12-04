/**
 * rmx-server's real responses against the zod contracts the edge parses them with. The fixtures are written by
 * the Rust test `exchange/crates/rmx-server/tests/http_api.rs` (`every_endpoint_answers_in_contract_shape`) when
 * run with `RMX_WRITE_FIXTURES=1` against a real Postgres; regenerate them whenever rmx-server's JSON changes.
 * `.strict()` here (not in the edge) so a field rmx-server adds without a contract entry fails loudly.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { z } from 'zod';
import {
  accountResponse,
  bookResponse,
  cancelAllResponse,
  candlesResponse,
  firmsResponse,
  leaderboardUpstream,
  marketsResponse,
  newsResponse,
  order,
  ordersResponse,
  fillsResponse,
  seasonResponse,
  tickerResponse,
  tradesResponse,
  upstreamError,
  EXCHANGE_ERROR_CODES,
} from '@/lib/exchange/contracts';

const DIR = join(__dirname, 'fixtures', 'rmx-server');
const load = (name: string): unknown => JSON.parse(readFileSync(join(DIR, `${name}.json`), 'utf8'));

/** Deep `.strict()`: unknown keys anywhere are errors. */
function strict(schema: z.ZodTypeAny): z.ZodTypeAny {
  if (schema instanceof z.ZodObject) {
    const shape = Object.fromEntries(Object.entries(schema.shape).map(([k, v]) => [k, strict(v as z.ZodTypeAny)]));
    return z.object(shape).strict();
  }
  if (schema instanceof z.ZodArray) return z.array(strict(schema.element as z.ZodTypeAny));
  if (schema instanceof z.ZodNullable) return strict(schema.unwrap() as z.ZodTypeAny).nullable();
  if (schema instanceof z.ZodOptional) return strict(schema.unwrap() as z.ZodTypeAny).optional();
  return schema;
}

const CASES: Record<string, z.ZodTypeAny> = {
  markets: marketsResponse,
  ticker: tickerResponse,
  book: bookResponse,
  trades: tradesResponse,
  candles: candlesResponse,
  index_candles: candlesResponse,
  news: newsResponse,
  account: accountResponse,
  account_short: accountResponse,
  order,
  orders: ordersResponse,
  cancelled_order: order,
  cancel_all: cancelAllResponse,
  fills: fillsResponse,
  leaderboard: leaderboardUpstream,
  season: seasonResponse,
  firms: firmsResponse,
  error: upstreamError,
};

describe('rmx-server responses match lib/exchange/contracts.ts', () => {
  it('has a fixture for every case and a case for every fixture', () => {
    const files = readdirSync(DIR).map((f) => f.replace(/\.json$/, '')).sort();
    expect(files).toEqual(Object.keys(CASES).sort());
  });

  for (const [name, schema] of Object.entries(CASES)) {
    it(`${name} validates (strictly: no extra fields)`, () => {
      const data = load(name);
      if (Array.isArray(data)) expect(data.length, `${name} fixture should not be empty`).toBeGreaterThan(0);
      const r = strict(schema).safeParse(data);
      expect(r.success, r.success ? '' : JSON.stringify(r.error.issues.slice(0, 3))).toBe(true);
    });
  }

  it('the error fixture uses a documented code', () => {
    const e = upstreamError.parse(load('error'));
    expect(EXCHANGE_ERROR_CODES).toContain(e.error.code);
  });

  it('a short comes through with negative qty and its margin fields', () => {
    const a = accountResponse.parse(load('account_short'));
    expect(a.positions[0]).toMatchObject({ qty: '-4.0000', side: 'short', locked: '18.00' });
    expect(a).toMatchObject({ marginUsed: '18.00', marginStatus: 'ok', maintenance: '3.60' });
    expect(EXCHANGE_ERROR_CODES).toContain('insufficient_margin');
  });

  it('firms never carry positions', () => {
    for (const f of load('firms') as Record<string, unknown>[]) expect(f).not.toHaveProperty('positions');
  });
});
