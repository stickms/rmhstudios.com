/**
 * What the TypeScript of the daily puzzles does, for `tests/parity.rs` to repeat: the day, the seeded draws, the store
 * and the score it sends, the readers of stored results and the statistics.
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/daily/trace.ts
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { DESK_MODES } from '@/lib/daily-puzzles/desk-modes';
import { buildLocalRows } from '@/lib/daily-puzzles/local-rows';
import * as store from '@/lib/daily-puzzles/persistence';
import * as shapes from '@/lib/daily-puzzles/result-shapes';
import { createSeededRng, formatDateKey, getDateSeed, getPuzzleNumber, seededShuffle } from '@/lib/daily-puzzles/seed';
import { computeDailyStats } from '@/lib/daily-puzzles/stats';

const dice = createSeededRng(12345);
const int = (n: number) => Math.floor(dice() * n);
const pick = <T>(of: readonly T[]): T => of[int(of.length)]!;

// ── The day ──
const nyDay = (ms: number) => new Date(ms).toLocaleDateString('en-CA', { timeZone: 'America/New_York' });
const wall = (ms: number) => {
  const parts = new Intl.DateTimeFormat('en-US', {
    timeZone: 'America/New_York',
    hour12: false,
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  }).formatToParts(new Date(ms));
  const val = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? 0);
  return (val('hour') % 24) * 3600 + val('minute') * 60 + val('second');
};
const instants: number[] = [];
for (let y = 2025; y <= 2030; y++) {
  // Around the changes of the clocks and around midnights.
  for (const at of [Date.UTC(y, 2, 1, 5), Date.UTC(y, 10, 1, 4), Date.UTC(y, 0, 1, 5), Date.UTC(y, 6, 1, 4)]) {
    for (let d = 0; d < 8; d++) instants.push(at + d * 86_400_000 + pick([-1000, 0, 1000, 3_600_000, 7_200_000]));
  }
}
for (let i = 0; i < 300; i++) instants.push(Date.UTC(2026, 0, 1) + int(6 * 365 * 86400) * 1000 + int(1000));
const days = instants.map((ms) => {
  const key = nyDay(ms);
  const date = new Date(`${key}T00:00:00`);
  return {
    ms,
    key: formatDateKey(date),
    seed: getDateSeed(date),
    number: getPuzzleNumber(date),
    weekday: date.getDay(),
    left: (86400 - wall(ms)) * 1000,
    iso: new Date(ms).toISOString(),
  };
});

const draws = [1, 7, 20260401, 20261230, 2147483647, 4294967295].map((seed) => {
  const rng = createSeededRng(seed);
  return { seed, draws: [rng(), rng(), rng(), rng()], shuffled: seededShuffle([0, 1, 2, 3, 4, 5, 6, 7], rng) };
});

// ── The store ──
const local = new Map<string, string>();
const sent: string[] = [];
let answers: unknown = {};
Object.assign(globalThis, {
  localStorage: {
    getItem: (k: string) => local.get(k) ?? null,
    setItem: (k: string, v: string) => void local.set(k, v),
    removeItem: (k: string) => void local.delete(k),
  },
});
globalThis.fetch = (async (_url: unknown, init?: { method?: string; body?: unknown }) => {
  if (init?.method === 'POST') sent.push(String(init.body));
  const body = JSON.stringify(init?.method === 'POST' ? { success: true } : answers);
  return new Response(body, { status: 200, headers: { 'content-type': 'application/json' } });
}) as typeof fetch;

const ids = DESK_MODES.map((m) => m.id);
const word = () => pick(['Ada', 'Bo "the" Fox', 'café', 'x\\y', '', '🔮', 'line', 'two words']);
const day = () => `2026-12-${String(20 + int(11)).padStart(2, '0')}`;
const maybe = <T>(v: T): T | undefined => (dice() < 0.8 ? v : undefined);
const junk = (): unknown => pick([null, 1, 'x', true, [], {}, [1, 'a', true], -2.5]);
const or = (v: unknown) => (dice() < 0.85 ? v : junk());
const list = <T>(f: () => T) => Array.from({ length: int(5) }, f);
function resultOf(mode: string): Record<string, unknown> {
  switch (mode) {
    case 'alibi':
      return { guesses: list(word), solved: dice() < 0.5, failed: dice() < 0.5 };
    case 'chainlink':
      return { chain: list(word), completed: true, gaveUp: dice() < 0.5 };
    case 'outcast':
      return { correctRounds: list(() => dice() < 0.5), selectedNames: list(word) };
    case 'spectrum':
      return {
        accuracy: int(11),
        points: pick([0, 30, 60, 100, 150]),
        itemScores: list(() => ({ name: word(), playerRank: 1 + int(5), trueRank: 1 + int(5), score: int(3) })),
      };
    case 'impostor':
      return { foundFakes: list(word), guessNumber: pick([1, 2]), confirmedReal: list(() => int(5)) };
    case 'globeset':
      return {
        sizes: list(() => 3 + int(5)),
        misses: int(4),
        hints: int(3),
        solverUsed: dice() < 0.3,
        solverFrom: pick([null, 2]),
      };
    default:
      return { moves: maybe(int(40)), dnf: dice() < 0.3, hintUsed: dice() < 0.3, optimalMoves: maybe(int(10)) };
  }
}
const run = (mode: string, date: string) => ({
  puzzleDate: date,
  score: pick([0, 30, 100, 150, 175, 12.5]),
  timeSeconds: pick([null, 0, 75, 3700]),
  resultJson: resultOf(mode),
  completedAt: new Date(Date.UTC(2026, 11, 30, int(24), int(60), int(60), int(1000))).toISOString(),
});

const stores: unknown[] = [];
for (let i = 0; i < 60; i++) {
  local.clear();
  const initial = pick([
    null,
    '',
    'nonsense',
    '{"version":1}',
    '[1]',
    '{"version":1,"results":{},"newer":{"a":[1,2]}}',
    JSON.stringify({ version: 2, results: { later: { x: 1 }, alibi: { '2026-12-22': { mystery: true } } } }),
  ]);
  if (initial !== null) local.set('rmh-daily-puzzles', initial);
  const steps: unknown[] = [];
  for (let s = 0; s < 6; s++) {
    const mode = pick(ids);
    const date = day();
    sent.length = 0;
    if (dice() < 0.25) {
      const results: Record<string, unknown> = {};
      for (let n = int(3); n > 0; n--) {
        const d = day();
        results[d] = run(mode, d);
      }
      answers = { results, gameMode: mode };
      await store.syncFromServer(mode);
      steps.push({ sync: mode, answer: JSON.stringify(answers), text: local.get('rmh-daily-puzzles') ?? null });
    } else {
      const result = run(mode, date);
      store.saveResultWithSync(mode, date, result, true);
      await new Promise((r) => setTimeout(r, 0));
      steps.push({ save: mode, date, result: JSON.stringify(result), text: local.get('rmh-daily-puzzles'), body: sent[0] });
    }
  }
  stores.push({ initial, steps });
}

// ── The readers ──
const readers = {
  alibi: [shapes.hasAlibiResult, shapes.readAlibiResult],
  chainlink: [shapes.hasChainlinkResult, shapes.readChainlinkResult],
  outcast: [shapes.hasOutcastResult, shapes.readOutcastResult],
  spectrum: [shapes.hasSpectrumResult, shapes.readSpectrumResult],
  impostor: [shapes.hasImpostorResult, shapes.readImpostorResult],
  globeset: [undefined, shapes.readGlobeSetResult],
  'lights-out': [undefined, shapes.readLightsOutResult],
} as const;
const read: unknown[] = [];
for (let i = 0; i < 300; i++) {
  const mode = pick(ids) as keyof typeof readers;
  const good = resultOf(mode);
  for (const key of Object.keys(good)) if (dice() < 0.3) good[key] = junk();
  const raw = or(good) ?? null;
  const [has, reader] = readers[mode];
  read.push({ mode, raw: JSON.stringify(raw), has: has ? has(raw) : null, read: reader(raw) });
}

// ── The statistics ──
const stats: unknown[] = [];
for (let i = 0; i < 40; i++) {
  const today = `2026-12-${28 + int(3)}`;
  const results: Record<string, Record<string, ReturnType<typeof run>>> = {};
  for (let n = int(40); n > 0; n--) {
    const mode = pick(ids);
    const date = day();
    (results[mode] ??= {})[date] = run(mode, date);
  }
  const history = list(() => ({
    dateKey: day(),
    moves: int(70),
    solved: true,
    dnf: dice() < 0.3,
    hintUsed: false,
    shapeLabel: 'Square',
  }));
  stats.push({
    today,
    store: JSON.stringify({ version: 1, results }),
    history: JSON.stringify(history),
    stats: computeDailyStats(buildLocalRows(results, history), today),
  });
}

const modes = DESK_MODES.map((m) => [m.id, m.title, m.emoji, m.descriptionKey, m.descriptionDefault, m.accent]);
writeFileSync(
  join(import.meta.dirname, 'tests/parity.json'),
  `${JSON.stringify({ modes, days, draws, stores, read, stats })}\n`,
);
