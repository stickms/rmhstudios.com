/**
 * RMexcHange research archive (spec "Research archive"): one gzip CSV per dataset per UTC day in the media bucket,
 * `exchange/<dataset>/YYYY/MM/YYYY-MM-DD.csv.gz`, plus `exchange/README.md` describing the columns.
 *
 * - trades, news, firms come from Postgres (`exchange_trade`, `exchange_news`, `exchange_firm_stats`);
 * - bbo and depth come from the hourly gzip segments rmx-server records on the `exchange-archive` volume
 *   (`EXCHANGE_ARCHIVE_DIR`, mounted read-only here). A day is a header member followed by its segments, byte for
 *   byte: gzip members back to back are one valid gzip stream.
 *
 * Each object is uploaded with a Content-MD5 and HEAD-checked (size + ETag) before its `exchange_archive` row is
 * written. That row is what lets rmx-server delete the day's trades past 7 days and the local segments, so nothing is
 * deleted before its copy is proven. The job runs hourly, so a failed or missed day is retried on the next run;
 * uploads are idempotent (same key, same bytes).
 *
 * Why here and not in rmx-server: this worker already holds the S3 client and credentials (lib/storage/s3.server),
 * and the engine container stays without object-store credentials, TLS or an HTTP client.
 */
import { createHash } from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import { Readable } from 'node:stream';
import { createGunzip, gzipSync } from 'node:zlib';
import { prisma } from '@/lib/prisma.server';
import { getObjectSize, putObjectVerified, s3Configured } from '@/lib/storage/s3.server';
import { rmxRequest } from '@/lib/exchange/client.server';
import { marketsResponse } from '@/lib/exchange/contracts';

export const EXCHANGE_ARCHIVE_QUEUE = 'exchange.archive';
/** Hourly at :40 — after the firm feed's 15-minute delay and the last segment of the day has closed. */
export const EXCHANGE_ARCHIVE_CRON = '40 * * * *';
/** Objects uploaded per run at most, so a long backlog is spread over runs instead of one long job. */
const MAX_PER_RUN = 12;
/** A day becomes archivable this long after it ends (firm stats are public 15 minutes late). */
const SETTLE_MS = 30 * 60_000;
const PAGE = 50_000;
const DAY_MS = 86_400_000;
const DEPTH_LEVELS = 10;

export type Dataset = 'trades' | 'bbo' | 'depth' | 'news' | 'firms';
export const DATASETS: readonly Dataset[] = ['trades', 'bbo', 'depth', 'news', 'firms'];
const SEGMENTED: ReadonlySet<Dataset> = new Set(['bbo', 'depth']);

export const HEADERS: Record<Dataset, string> = {
  trades: 'ts,symbol,price,qty,aggressor,trade_id',
  bbo: 'ts,symbol,bid,bid_qty,ask,ask_qty',
  depth: [
    'ts,symbol',
    ...['bid', 'ask'].flatMap((side) =>
      Array.from({ length: DEPTH_LEVELS }, (_, i) => `${side}${i + 1},${side}${i + 1}_qty`),
    ),
  ].join(','),
  news: 'ts,news_id,symbols,headline',
  firms: 'ts,firm_id,equity,pnl_day,pnl_season,volume,market_share_pct,avg_spread_bp',
};

export const README_KEY = 'exchange/README.md';
export const README = `# RMexcHange research archive

Market data from RMexcHange (rmhstudios.com/rmexchange), a simulated exchange. One gzip-compressed CSV per dataset
per UTC day: \`exchange/<dataset>/YYYY/MM/YYYY-MM-DD.csv.gz\`. Each file starts with a header row. Every \`ts\` is
milliseconds since the Unix epoch, UTC; the UTC day of \`ts\` decides the file. Prices are decimal RMHUSD ("123.45");
quantities are decimals with the instrument's quantity decimals (stocks 0, crypto 4). Only data the public API and
WebSocket already show is included: no order-by-order feed, no account data, nothing about the simulation's hidden
state.

Files may be gzip multi-member streams (gzip, zcat, Python's gzip, pandas and most readers handle them). A day the
exchange was down for, or before a dataset was recorded, may be short or hold only the header.

## trades/
Every trade, in engine order.
| column | meaning |
|---|---|
| ts | trade time |
| symbol | instrument |
| price | trade price |
| qty | quantity |
| aggressor | \`buy\` or \`sell\`: the side of the order that took liquidity |
| trade_id | trade id (the engine sequence number; increasing) |

## bbo/
Best bid and ask whenever they change, as of each 50 ms book batch of the public \`book:<SYM>\` feed.
| column | meaning |
|---|---|
| ts | engine time of the batch |
| symbol | instrument |
| bid, bid_qty | best bid price and the total quantity at it; empty when there is no bid |
| ask, ask_qty | best ask price and the total quantity at it; empty when there is no ask |

## depth/
The top ${DEPTH_LEVELS} price levels of every instrument's book, once a second (what \`GET /markets/{sym}/book\` returns).
| column | meaning |
|---|---|
| ts | engine time of the snapshot |
| symbol | instrument |
| bid1, bid1_qty … bid${DEPTH_LEVELS}, bid${DEPTH_LEVELS}_qty | bid levels, best first; empty past the book's depth |
| ask1, ask1_qty … ask${DEPTH_LEVELS}, ask${DEPTH_LEVELS}_qty | ask levels, best first; empty past the book's depth |

## news/
Headlines as published on the \`news\` channel.
| column | meaning |
|---|---|
| ts | publication time |
| news_id | headline id |
| symbols | affected instruments, \`;\`-separated (empty: market-wide) |
| headline | the text |

## firms/
The market-making firms' public stats, sampled each minute and published 15 minutes later (\`GET /firms\`).
| column | meaning |
|---|---|
| ts | when the sample was taken |
| firm_id | firm slug |
| equity | firm equity, RMHUSD |
| pnl_day | P&L since the UTC day began, RMHUSD |
| pnl_season | P&L this season, RMHUSD |
| volume | notional traded this season, RMHUSD |
| market_share_pct | share of all traded notional this season, percent |
| avg_spread_bp | average quoted spread, basis points |
`;

// ─── Formatting ──────────────────────────────────────────────────────────

/** `v / 10^d` with exactly `d` decimals, like rmx-server's `fmt::dec`. */
export function dec(v: bigint, d: number): string {
  if (d === 0) return v.toString();
  const neg = v < 0n;
  const a = neg ? -v : v;
  const s = 10n ** BigInt(d);
  return `${neg ? '-' : ''}${a / s}.${(a % s).toString().padStart(d, '0')}`;
}

/** RFC 4180 field: quoted only when it holds a comma, quote or line break. */
export function csvField(s: string): string {
  return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

export function objectKey(dataset: Dataset, day: string): string {
  return `exchange/${dataset}/${day.slice(0, 4)}/${day.slice(5, 7)}/${day}.csv.gz`;
}

export function dayOf(ms: number): string {
  return new Date(ms).toISOString().slice(0, 10);
}

/** Every day from `from` through `to`, inclusive (YYYY-MM-DD). */
export function daysBetween(from: string, to: string): string[] {
  const out: string[] = [];
  for (let t = Date.parse(`${from}T00:00:00Z`); t <= Date.parse(`${to}T00:00:00Z`); t += DAY_MS) out.push(dayOf(t));
  return out;
}

// ─── Building a day ──────────────────────────────────────────────────────

interface Built {
  body: Buffer;
  rows: number;
}

/** A day from Postgres: the header, then one gzip member per page of rows. */
async function fromPages(dataset: Dataset, pages: AsyncIterable<string[]>): Promise<Built> {
  const parts = [gzipSync(`${HEADERS[dataset]}\n`)];
  let rows = 0;
  for await (const lines of pages) {
    if (!lines.length) continue;
    rows += lines.length;
    parts.push(gzipSync(`${lines.join('\n')}\n`));
  }
  return { body: Buffer.concat(parts), rows };
}

function range(day: string) {
  const gte = new Date(`${day}T00:00:00Z`);
  return { gte, lt: new Date(gte.getTime() + DAY_MS) };
}

async function* tradePages(day: string, qtyDecimals: Map<string, number>): AsyncIterable<string[]> {
  let after = -1n;
  for (;;) {
    const rows = await prisma.exchangeTrade.findMany({
      where: { ts: range(day), id: { gt: after } },
      orderBy: { id: 'asc' },
      take: PAGE,
      select: { id: true, symbol: true, price: true, qty: true, aggressor: true, ts: true },
    });
    if (!rows.length) return;
    after = rows[rows.length - 1].id;
    yield rows.map((r) => {
      const d = qtyDecimals.get(r.symbol);
      if (d === undefined) throw new Error(`unknown symbol ${r.symbol}`);
      return `${r.ts.getTime()},${r.symbol},${dec(r.price, 2)},${dec(r.qty, d)},${r.aggressor},${r.id}`;
    });
    if (rows.length < PAGE) return;
  }
}

async function* newsPages(day: string): AsyncIterable<string[]> {
  // bounded: one UTC day of headlines (a few hundred at most)
  const rows = await prisma.exchangeNews.findMany({ where: { ts: range(day) }, orderBy: { id: 'asc' } });
  yield rows.map(
    (r) => `${r.ts.getTime()},${r.id},${csvField(r.symbols.join(';'))},${csvField(r.headline.replace(/\r?\n/g, ' '))}`,
  );
}

async function* firmPages(day: string): AsyncIterable<string[]> {
  // bounded: one UTC day of per-minute samples, 5 firms x 1,440
  const rows = await prisma.exchangeFirmStats.findMany({
    where: { ts: range(day) },
    orderBy: [{ ts: 'asc' }, { firmId: 'asc' }],
  });
  yield rows.map(
    (r) =>
      `${r.ts.getTime()},${r.firmId},${dec(r.equity, 2)},${dec(r.pnlDay, 2)},${dec(r.pnlSeason, 2)},${dec(r.volume, 2)},${dec(r.marketShare, 2)},${r.avgSpreadBp.toFixed(2)}`,
  );
}

/** Newlines in a gzip (multi-member) stream; throws on a corrupt one, so a bad segment is never uploaded. */
export async function countLines(gz: Buffer): Promise<number> {
  let n = 0;
  for await (const chunk of Readable.from([gz]).pipe(createGunzip()) as AsyncIterable<Buffer>) {
    for (let i = chunk.indexOf(10); i !== -1; i = chunk.indexOf(10, i + 1)) n++;
  }
  return n;
}

/** Finished segments of a recorded day, in order; null while one is still being written (`.part`). */
export async function daySegments(dir: string, dataset: Dataset, day: string): Promise<string[] | null> {
  const d = path.join(dir, dataset, day);
  const names = await fs.readdir(d).catch(() => [] as string[]);
  if (names.some((n) => n.endsWith('.part'))) return null;
  return names
    .filter((n) => n.endsWith('.csv.gz'))
    .sort()
    .map((n) => path.join(d, n));
}

async function fromSegments(dataset: Dataset, files: string[]): Promise<Built> {
  const body = Buffer.concat([
    gzipSync(`${HEADERS[dataset]}\n`),
    ...(await Promise.all(files.map((f) => fs.readFile(f)))),
  ]);
  return { body, rows: (await countLines(body)) - 1 };
}

// ─── The run ─────────────────────────────────────────────────────────────

export interface ArchiveResult {
  uploaded: string[];
  failed: string[];
  pending: number;
}

async function dbFirstDay(dataset: Dataset): Promise<string | null> {
  const min =
    dataset === 'trades'
      ? (await prisma.exchangeTrade.aggregate({ _min: { ts: true } }))._min.ts
      : dataset === 'news'
        ? (await prisma.exchangeNews.aggregate({ _min: { ts: true } }))._min.ts
        : (await prisma.exchangeFirmStats.aggregate({ _min: { ts: true } }))._min.ts;
  return min ? dayOf(min.getTime()) : null;
}

/** `{symbol: qtyDecimals}` from rmx-server's market list. */
async function loadQtyDecimals(): Promise<Map<string, number>> {
  const r = await rmxRequest({ method: 'GET', path: '/v1/markets', userId: null }, marketsResponse);
  if (!r.ok) throw new Error(`markets: ${r.code}`);
  return new Map(r.data.map((m) => [m.symbol, m.qtyDecimals]));
}

/**
 * Archives every finished day not archived yet, oldest first, at most {@link MAX_PER_RUN} objects. Days come from
 * each table's oldest row (Postgres datasets) or the day directories on the volume (bbo, depth).
 */
export async function runExchangeArchive(
  now = Date.now(),
  dir = process.env.EXCHANGE_ARCHIVE_DIR,
): Promise<ArchiveResult> {
  const result: ArchiveResult = { uploaded: [], failed: [], pending: 0 };
  if (!s3Configured()) return result;
  const lastDay = dayOf(now - SETTLE_MS - DAY_MS);
  // bounded: two short columns, five rows per archived day (~1,800 a year)
  const done = new Set(
    (await prisma.exchangeArchive.findMany({ select: { dataset: true, day: true } })).map(
      (r) => `${r.dataset}/${dayOf(r.day.getTime())}`,
    ),
  );

  const todo: { dataset: Dataset; day: string }[] = [];
  for (const dataset of DATASETS) {
    let days: string[];
    if (SEGMENTED.has(dataset)) {
      days = dir
        ? (await fs.readdir(path.join(dir, dataset)).catch(() => [] as string[])).filter((d) =>
            /^\d{4}-\d{2}-\d{2}$/.test(d),
          )
        : [];
    } else {
      const first = await dbFirstDay(dataset);
      days = first ? daysBetween(first, lastDay) : [];
    }
    for (const day of days.sort()) if (day <= lastDay && !done.has(`${dataset}/${day}`)) todo.push({ dataset, day });
  }
  todo.sort((a, b) => a.day.localeCompare(b.day));
  result.pending = Math.max(0, todo.length - MAX_PER_RUN);

  let qtyDecimals: Map<string, number> | null = null;
  for (const { dataset, day } of todo.slice(0, MAX_PER_RUN)) {
    const key = objectKey(dataset, day);
    try {
      let built: Built;
      if (dataset === 'trades') {
        qtyDecimals ??= await loadQtyDecimals();
        built = await fromPages(dataset, tradePages(day, qtyDecimals));
      } else if (dataset === 'news') {
        built = await fromPages(dataset, newsPages(day));
      } else if (dataset === 'firms') {
        built = await fromPages(dataset, firmPages(day));
      } else {
        const files = await daySegments(dir!, dataset, day);
        if (!files) continue; // a segment of this day is still open (or awaits salvage at the next restart)
        built = await fromSegments(dataset, files);
      }
      const md5 = createHash('md5').update(built.body).digest('hex');
      if (!(await putObjectVerified(key, built.body, 'application/gzip', md5))) {
        throw new Error('stored object does not match (size or MD5)');
      }
      const row = { key, bytes: BigInt(built.body.length), md5, rows: BigInt(built.rows), verifiedAt: new Date() };
      await prisma.exchangeArchive.upsert({
        where: { dataset_day: { dataset, day: new Date(`${day}T00:00:00Z`) } },
        create: { dataset, day: new Date(`${day}T00:00:00Z`), ...row },
        update: row,
      });
      result.uploaded.push(key);
    } catch (e) {
      result.failed.push(key);
      console.error('[exchange.archive] failed', key, (e as Error)?.message);
    }
  }

  if (result.uploaded.length || (await getObjectSize(README_KEY)) !== Buffer.byteLength(README)) {
    const body = Buffer.from(README);
    await putObjectVerified(
      README_KEY,
      body,
      'text/markdown; charset=utf-8',
      createHash('md5').update(body).digest('hex'),
    );
  }
  return result;
}

export async function registerExchangeArchiveCron(boss: {
  createQueue: (name: string) => Promise<unknown>;
  schedule: (name: string, cron: string, data: object, options: object) => Promise<unknown>;
  work: (name: string, handler: () => Promise<void>) => Promise<unknown>;
}): Promise<void> {
  await boss.createQueue(EXCHANGE_ARCHIVE_QUEUE);
  await boss.schedule(EXCHANGE_ARCHIVE_QUEUE, EXCHANGE_ARCHIVE_CRON, {}, { tz: 'UTC' });
  await boss.work(EXCHANGE_ARCHIVE_QUEUE, async () => {
    const r = await runExchangeArchive();
    if (r.uploaded.length || r.failed.length) console.warn('[exchange.archive]', r);
  });
}
