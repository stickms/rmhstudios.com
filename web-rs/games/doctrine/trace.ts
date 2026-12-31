/**
 * The sums RMH Strategies' pages do for themselves, done by the TypeScript, for the Rust ones to repeat
 * (`scripts/web-rs/traces.ts`): each "act" is a question drawn by the seed, and the state is its answer.
 */
import { RANKS } from '@features/doctrine/engine/constants';
import { aggregateReactions, calculateDivisiveness } from '@features/doctrine/engine/divisiveness';
import { labelKeyFor, LEDGER_ACTIONS } from '@features/doctrine/engine/ledger';
import { mulberry32 } from '@/lib/core/rng';

// `getRank` stands beside the database's code, which wants an address before it will load. It is never dialled.
process.env.DATABASE_URL ||= 'postgres://nobody:nothing@127.0.0.1:1/none';
const { getRank } = await import('@features/doctrine/engine/reputation');

/** `xp-bar.tsx`. */
function bar(xp: number) {
  const rank = getRank(xp);
  const next = RANKS[RANKS.findIndex((r) => r.name === rank.name) + 1];
  const progress = next ? ((xp - rank.minXp) / (next.minXp - rank.minXp)) * 100 : 100;
  return {
    rank: rank.name,
    next: next?.name ?? '',
    width: Math.min(100, progress) / 100,
  };
}

/** `useDoctrineCountdown.ts` and `countdown-timer.tsx`. */
function countdown(target: number, now: number) {
  const diff = target - now;
  if (diff <= 0) return '';
  const total = Math.floor(diff / 1000);
  const hours = Math.floor(total / 3600);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${hours > 0 ? `${two(hours)}:` : ''}${two(Math.floor((total % 3600) / 60))}:${two(total % 60)}`;
}

/** `activity-heatmap.tsx` in UTC. */
function heatmap(data: Record<string, number>, today: number, weeks: number) {
  const cells: Array<{ date: string; count: number }> = [];
  for (let i = weeks * 7 - 1; i >= 0; i--) {
    const date = new Date(today - i * 86_400_000).toISOString().slice(0, 10);
    cells.push({ date, count: data[date] ?? 0 });
  }
  const most = Math.max(1, ...cells.map((c) => c.count));
  return cells.map(({ date, count }) => {
    const share = count / most;
    const level = count === 0 ? 0 : share > 0.75 ? 4 : share > 0.5 ? 3 : share > 0.25 ? 2 : 1;
    return { date, count, level };
  });
}

const NOW = Date.UTC(2026, 11, 30, 12);

export function* trace(seed: number) {
  const next = mulberry32(seed);
  const upTo = (n: number) => Math.floor(next() * n);
  yield [{}];
  for (let i = 0; i < 80; i++) {
    const kind = upTo(8);
    if (kind === 0) {
      const xp = next() < 0.3 ? RANKS[upTo(RANKS.length)]!.minXp - upTo(2) : upTo(70_000);
      yield [{ bar: { xp: Math.max(0, xp) } }, bar(Math.max(0, xp))];
    } else if (kind === 1) {
      const names = ['FIRE', 'BASED', 'MID', 'CRINGE', 'TRASH', 'TUNG', 'OTHER'];
      const weights = names.map(() => (next() < 0.4 ? 0 : upTo(9)));
      const reactions = names.flatMap((name, at) => Array<string>(weights[at]!).fill(name));
      const counts = aggregateReactions(reactions.map((reaction) => ({ reaction })));
      yield [{ reactions: { names: reactions } }, { counts, di: calculateDivisiveness(counts) }];
    } else if (kind === 2) {
      const action = next() < 0.2 ? 'RETIRED' : LEDGER_ACTIONS[upTo(LEDGER_ACTIONS.length)]!;
      yield [{ label: { action } }, { key: labelKeyFor(action) }];
    } else if (kind === 3) {
      const target = NOW + upTo(200_000_000) - 2000;
      yield [{ countdown: { target, now: NOW } }, { said: countdown(target, NOW) }];
    } else if (kind === 4) {
      const x = next() < 0.5 ? upTo(400_000) / 1000 : upTo(4000) / 20;
      yield [{ fixed: { x } }, { said: x.toFixed(1) }];
    } else if (kind === 5) {
      const weeks = 1 + upTo(16);
      const today = NOW + upTo(4000) * 86_400_000;
      const data: Record<string, number> = {};
      for (let k = upTo(12); k > 0; k--) {
        data[new Date(today - upTo(weeks * 7) * 86_400_000).toISOString().slice(0, 10)] = upTo(9);
      }
      yield [
        { heatmap: { data, today: Math.floor(today / 86_400_000), weeks } },
        { cells: heatmap(data, today, weeks) },
      ];
    } else if (kind === 6) {
      const iso = new Date(upTo(2_000_000_000) * 1000 + upTo(1000)).toISOString();
      yield [{ instant: { iso } }, { ms: Date.parse(iso), day: iso.slice(0, 10) }];
    } else {
      const mode = ['alibi', 'spectrum', 'outcast', 'chainlink', 'impostor'][upTo(5)]!;
      const [correct, score, time, difficulty] = [next() < 0.7, upTo(2000), upTo(100_000), 1 + upTo(5)];
      const text = `RMH Strategies — ${mode.toUpperCase()}\n${correct ? '✅' : '❌'} Score: ${score} | Time: ${(time / 1000).toFixed(1)}s | Difficulty: ${'★'.repeat(difficulty)}\n2026-12-30\nrmhstudios.com/strategies/puzzles`;
      yield [{ share: { mode, correct, score, time, difficulty } }, { text }];
    }
  }
}
