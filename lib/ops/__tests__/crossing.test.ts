import { createHmac } from 'node:crypto';
import { createSocket, type Socket } from 'node:dgram';
import { afterEach, describe, expect, it } from 'vitest';
import { askCrossing } from '../crossing.server';
import { effectiveRules, evaluateRules, METRIC_ALARMS, type SeriesRow } from '../alarm-rules';
import { newRollupMemory, rollup } from '../metrics-rollup';
import { buildSeries, CHART_METRICS, PLAIN_CHARTS } from '../series';

// The crossing's numbers: how the jobs worker asks for them, what of them is kept each minute, and what pages.

const SECRET = 'a secret of at least thirty-two letters';
const NOW = 1_800_000_000_000;
const MIN = 60_000;

const open: Socket[] = [];
afterEach(() => open.splice(0).forEach((socket) => socket.close()));

/** A stand-in for the crossing: checks the note as the crossing does and answers what `say` makes of the nonce. */
async function crossing(say: (nonce: Buffer) => Buffer): Promise<{ env: Record<string, string>; asked: Buffer[] }> {
  const socket = createSocket('udp4');
  open.push(socket);
  const asked: Buffer[] = [];
  socket.on('message', (packet, from) => {
    asked.push(packet);
    socket.send(say(packet.subarray(5, 13)), from.port, from.address);
  });
  await new Promise<void>((done) => socket.bind(0, '127.0.0.1', done));
  return {
    asked,
    env: {
      CROSSING_HOST: 'play.example.test',
      CROSSING_INTERNAL_HOST: '127.0.0.1',
      CROSSING_PORT: String(socket.address().port),
      CROSSING_SECRET: SECRET,
    },
  };
}

function answer(nonce: Buffer, numbers: number[]): Buffer {
  const body = Buffer.alloc(48);
  numbers.forEach((n, i) => body.writeBigUInt64BE(BigInt(n), i * 8));
  return Buffer.concat([Buffer.from('RMHXs'), nonce, body]);
}

describe('askCrossing', () => {
  it('sends a signed, short-lived note and reads the six numbers', async () => {
    const { env, asked } = await crossing((nonce) => answer(nonce, [2, 5, 395, 1000, 10, 1]));
    expect(await askCrossing({ env, now: NOW })).toEqual({
      hosts: 2,
      lines: 5,
      free: 395,
      bytes: 1000,
      packets: 10,
      dropped: 1,
    });
    const packet = asked[0]!;
    expect(packet.subarray(0, 5).toString()).toBe('RMHXS');
    const [text, mac] = packet.subarray(13).toString().split('.') as [string, string];
    expect(mac).toBe(createHmac('sha256', SECRET).update(text).digest('base64url'));
    expect(JSON.parse(Buffer.from(text, 'base64url').toString())).toEqual({
      w: '',
      e: 0,
      u: '',
      r: 'stats',
      x: NOW / 1000 + 60,
    });
    // The crossing never answers with more than came in.
    expect(packet.length).toBeGreaterThan(answer(Buffer.alloc(8), []).length);
  });

  it('takes no answer that is not to its question', async () => {
    const { env } = await crossing(() => answer(Buffer.alloc(8), [1, 1, 1, 1, 1, 1]));
    expect(await askCrossing({ env, timeoutMs: 100 })).toBeNull();
  });

  it('is null without a crossing, without a key, and when nothing answers', async () => {
    const { env } = await crossing(() => Buffer.from('rubbish'));
    expect(await askCrossing({ env, timeoutMs: 100 })).toBeNull();
    expect(await askCrossing({ env: { ...env, CROSSING_HOST: '' } })).toBeNull();
    expect(await askCrossing({ env: { CROSSING_HOST: 'x' } })).toBeNull();
    expect(await askCrossing({ env: { ...env, CROSSING_PORT: '70000' } })).toBeNull();
  });
});

describe('rollup of the crossing', () => {
  const stats = (bytes: number, packets: number, dropped: number) => ({
    hosts: 2,
    lines: 300,
    free: 100,
    bytes,
    packets,
    dropped,
  });
  const values = (rows: ReturnType<typeof rollup>) =>
    Object.fromEntries(rows.filter((r) => r.metric.startsWith('crossing.')).map((r) => [r.metric, r.value]));

  it('keeps how full it is at once, and traffic from the second answer on', () => {
    const mem = newRollupMemory();
    expect(values(rollup([], {}, NOW, mem, stats(1_000_000, 1000, 100)))).toEqual({
      'crossing.hosts': 2,
      'crossing.lines': 300,
      'crossing.free': 100,
      'crossing.lines_used_pct': 75,
    });
    const rows = rollup([], {}, NOW + MIN, mem, stats(1_600_000, 1900, 200));
    expect(values(rows)).toMatchObject({
      'crossing.kbytes': 10,
      'crossing.packets': 900,
      'crossing.dropped': 100,
      'crossing.dropped_pct': 10,
    });
    expect(rows.find((r) => r.metric === 'crossing.dropped_pct')!.count).toBe(1000);
  });

  it('counts from nothing after a restart, and starts over after a minute without an answer', () => {
    const mem = newRollupMemory();
    rollup([], {}, NOW, mem, stats(900, 900, 9));
    expect(values(rollup([], {}, NOW + MIN, mem, stats(600, 30, 0)))['crossing.packets']).toBe(30);
    expect(values(rollup([], {}, NOW + 2 * MIN, mem, null))).toEqual({});
    expect(values(rollup([], {}, NOW + 3 * MIN, mem, stats(900, 60, 0)))['crossing.packets']).toBeUndefined();
  });

  it('gives no share of drops for a minute without traffic', () => {
    const mem = newRollupMemory();
    rollup([], {}, NOW, mem, stats(5, 5, 0));
    expect(values(rollup([], {}, NOW + MIN, mem, stats(5, 5, 0)))['crossing.dropped_pct']).toBeUndefined();
  });
});

describe('the alarms of the crossing', () => {
  const rows = (metric: string, value: number, count: number, minutes = 10): SeriesRow[] =>
    Array.from({ length: minutes }, (_, i) => ({
      at: new Date(NOW - i * MIN),
      metric,
      dim: '',
      count,
      p50: null,
      p95: null,
      p99: null,
      value,
    }));
  const active = (seen: SeriesRow[]) =>
    evaluateRules(effectiveRules([]), seen, NOW)
      .filter((e) => e.active)
      .map((e) => e.rule.id);

  it('M04 when more than 90% of the lines are taken', () => {
    expect(active(rows('crossing.lines_used_pct', 91, 0))).toEqual(['M04']);
    expect(active(rows('crossing.lines_used_pct', 90, 0))).toEqual([]);
  });

  it('M05 when more than 5% of the packets are dropped, given enough of them', () => {
    expect(active(rows('crossing.dropped_pct', 6, 500))).toEqual(['M05']);
    expect(active(rows('crossing.dropped_pct', 5, 500))).toEqual([]);
    expect(active(rows('crossing.dropped_pct', 50, 50))).toEqual([]);
  });

  it('has a runbook page for each', async () => {
    const { existsSync } = await import('node:fs');
    for (const id of new Set(METRIC_ALARMS.map((r) => r.id))) {
      expect(existsSync(`docs/runbooks/oncall/${id}.md`), id).toBe(true);
    }
  });
});

describe('the charts of the crossing', () => {
  it('draws the numbers no alarm watches, without a threshold', () => {
    const series = buildSeries(effectiveRules([]), [], '1h', NOW);
    for (const plain of PLAIN_CHARTS) {
      expect(CHART_METRICS).toContain(plain.metric);
      expect(series.find((s) => s.metric === plain.metric)).toMatchObject({ title: plain.title, thresholds: [] });
    }
  });
});
