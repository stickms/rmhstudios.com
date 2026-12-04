/**
 * RMexcHange research archive job (lib/exchange/archive.server.ts) against a mocked S3 and Prisma: CSV formatting,
 * a day built from rmx-server's segments (header member + segments) and from Postgres pages, the verify-before-record
 * rule (no `exchange_archive` row unless the HEAD matched), open segments holding a day back, and backfill order.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { gunzipSync, gzipSync } from 'node:zlib';

const h = vi.hoisted(() => ({
  puts: [] as { key: string; body: Buffer; md5: string }[],
  verify: (_key: string): boolean => true,
  archived: [] as { dataset: string; day: Date }[],
  upserts: [] as { dataset: string; day: Date; key: string; rows: bigint; md5: string }[],
  trades: [] as { id: bigint; symbol: string; price: bigint; qty: bigint; aggressor: string; ts: Date }[],
  news: [] as { id: bigint; ts: Date; symbols: string[]; headline: string }[],
}));

vi.mock('@/lib/storage/s3.server', () => ({
  s3Configured: () => true,
  getObjectSize: async () => null,
  putObjectVerified: async (key: string, body: Buffer, _ct: string, md5: string) => {
    h.puts.push({ key, body, md5 });
    return h.verify(key);
  },
}));
vi.mock('@/lib/exchange/client.server', () => ({
  rmxRequest: async () => ({
    ok: true,
    status: 200,
    data: [
      { symbol: 'PEAR', qtyDecimals: 0 },
      { symbol: 'RMHC', qtyDecimals: 4 },
    ],
  }),
}));
const minTs = (rows: { ts: Date }[]) => ({
  _min: { ts: rows.length ? rows.reduce((a, r) => (r.ts < a ? r.ts : a), rows[0].ts) : null },
});
const inRange = (ts: Date, w: { ts: { gte: Date; lt: Date } }) => ts >= w.ts.gte && ts < w.ts.lt;
vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    exchangeArchive: {
      findMany: async () => h.archived,
      upsert: async ({ create }: { create: (typeof h.upserts)[number] }) => {
        h.upserts.push(create);
      },
    },
    exchangeTrade: {
      aggregate: async () => minTs(h.trades),
      findMany: async ({ where, take }: { where: { ts: { gte: Date; lt: Date }; id: { gt: bigint } }; take: number }) =>
        h.trades.filter((t) => inRange(t.ts, where) && t.id > where.id.gt).slice(0, take),
    },
    exchangeNews: {
      aggregate: async () => minTs(h.news),
      findMany: async ({ where }: { where: { ts: { gte: Date; lt: Date } } }) =>
        h.news.filter((n) => inRange(n.ts, where)),
    },
    exchangeFirmStats: { aggregate: async () => ({ _min: { ts: null } }), findMany: async () => [] },
  },
}));

import {
  csvField,
  daysBetween,
  dec,
  HEADERS,
  objectKey,
  README,
  README_KEY,
  runExchangeArchive,
} from '@/lib/exchange/archive.server';

const NOW = Date.parse('2026-12-04T01:00:00Z');
let dir: string;

function segment(dataset: string, day: string, name: string, rows: string[]) {
  const d = path.join(dir, dataset, day);
  fs.mkdirSync(d, { recursive: true });
  fs.writeFileSync(path.join(d, name), gzipSync(rows.map((r) => `${r}\n`).join('')));
}

beforeEach(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'rmx-archive-'));
  h.puts = [];
  h.upserts = [];
  h.archived = [];
  h.trades = [];
  h.news = [];
  h.verify = () => true;
});
afterEach(() => fs.rmSync(dir, { recursive: true, force: true }));

describe('formatting', () => {
  it('formats decimals, CSV fields, keys and headers', () => {
    expect(dec(12345n, 2)).toBe('123.45');
    expect(dec(-5n, 2)).toBe('-0.05');
    expect(dec(15000n, 4)).toBe('1.5000');
    expect(dec(7n, 0)).toBe('7');
    expect(csvField('plain')).toBe('plain');
    expect(csvField('Pear, Inc. "beats"')).toBe('"Pear, Inc. ""beats"""');
    expect(objectKey('trades', '2026-12-03')).toBe('exchange/trades/2026/12/2026-12-03.csv.gz');
    expect(HEADERS.depth.split(',')).toHaveLength(42);
    expect(HEADERS.depth.endsWith('ask10,ask10_qty')).toBe(true);
    expect(daysBetween('2026-11-30', '2026-12-02')).toEqual(['2026-11-30', '2026-12-01', '2026-12-02']);
  });
});

describe('runExchangeArchive', () => {
  it('uploads finished days oldest first, segments and Postgres alike, and records each only after it verified', async () => {
    segment('bbo', '2026-12-03', '00-1.csv.gz', ['1,PEAR,1.00,1,1.01,2']);
    segment('bbo', '2026-12-03', '13-2.csv.gz', ['2,PEAR,1.00,1,,']);
    segment('bbo', '2026-12-04', '00-3.csv.gz', ['3,PEAR,1.00,1,1.01,2']); // today: not finished
    h.trades = [
      { id: 10n, symbol: 'RMHC', price: 101n, qty: 15000n, aggressor: 'buy', ts: new Date('2026-12-03T05:00:00Z') },
      { id: 11n, symbol: 'PEAR', price: 12345n, qty: 3n, aggressor: 'sell', ts: new Date('2026-12-03T15:00:00Z') },
    ];
    h.news = [
      { id: 4n, ts: new Date('2026-12-02T12:00:00Z'), symbols: ['PEAR', 'ABIT'], headline: 'Pear, Alphabit merge' },
    ];
    h.verify = (key) => !key.includes('/news/2026/12/2026-12-03');

    const r = await runExchangeArchive(NOW, dir);

    expect(r.uploaded).toEqual([
      'exchange/news/2026/12/2026-12-02.csv.gz',
      'exchange/trades/2026/12/2026-12-03.csv.gz',
      'exchange/bbo/2026/12/2026-12-03.csv.gz',
    ]);
    expect(r.failed).toEqual(['exchange/news/2026/12/2026-12-03.csv.gz']);
    // The failed object got no row: nothing downstream may delete its source.
    expect(h.upserts.map((u) => `${u.dataset}/${u.day.toISOString().slice(0, 10)}`)).toEqual([
      'news/2026-12-02',
      'trades/2026-12-03',
      'bbo/2026-12-03',
    ]);
    const body = (key: string) => gunzipSync(h.puts.find((p) => p.key === key)!.body).toString();
    expect(body('exchange/bbo/2026/12/2026-12-03.csv.gz')).toBe(
      `${HEADERS.bbo}\n1,PEAR,1.00,1,1.01,2\n2,PEAR,1.00,1,,\n`,
    );
    expect(body('exchange/trades/2026/12/2026-12-03.csv.gz')).toBe(
      `${HEADERS.trades}\n${Date.parse('2026-12-03T05:00:00Z')},RMHC,1.01,1.5000,buy,10\n${Date.parse('2026-12-03T15:00:00Z')},PEAR,123.45,3,sell,11\n`,
    );
    expect(body('exchange/news/2026/12/2026-12-02.csv.gz')).toBe(
      `${HEADERS.news}\n${Date.parse('2026-12-02T12:00:00Z')},4,PEAR;ABIT,"Pear, Alphabit merge"\n`,
    );
    const bbo = h.upserts.find((u) => u.dataset === 'bbo')!;
    expect(bbo.rows).toBe(2n);
    expect(bbo.md5).toMatch(/^[0-9a-f]{32}$/);
    expect(h.puts.find((p) => p.key === README_KEY)?.body.toString()).toBe(README);
  });

  it('skips archived days, and holds back a day whose segment is still open', async () => {
    segment('depth', '2026-12-02', '00-1.csv.gz', ['x']);
    segment('depth', '2026-12-03', '00-1.csv.gz', ['x']);
    fs.writeFileSync(path.join(dir, 'depth', '2026-12-03', '23-9.csv.gz.part'), 'partial');
    h.archived = [{ dataset: 'depth', day: new Date('2026-12-02T00:00:00Z') }];

    const r = await runExchangeArchive(NOW, dir);

    expect(r.uploaded).toEqual([]);
    expect(r.failed).toEqual([]);
    expect(h.puts.filter((p) => p.key !== README_KEY)).toEqual([]);
  });

  it('refuses a corrupt segment instead of uploading it', async () => {
    const d = path.join(dir, 'bbo', '2026-12-03');
    fs.mkdirSync(d, { recursive: true });
    fs.writeFileSync(path.join(d, '00-1.csv.gz'), Buffer.from('not gzip'));

    const r = await runExchangeArchive(NOW, dir);

    expect(r.failed).toEqual(['exchange/bbo/2026/12/2026-12-03.csv.gz']);
    expect(h.puts.filter((p) => p.key !== README_KEY)).toEqual([]);
    expect(h.upserts).toEqual([]);
  });
});
