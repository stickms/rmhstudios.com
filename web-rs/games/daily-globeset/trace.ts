/**
 * Runs of GlobeSet played by the TypeScript rules, for the Rust ones to repeat (`scripts/web-rs/traces.ts`): the deal,
 * presses on cards (claims and dead ends, `GlobeSetGame.toggle`), hints, the solver, and at the end the record, the
 * points and the share text.
 */
import { getPuzzleNumber } from '@/lib/daily-puzzles/seed';
import { BOARD_SIZE, xorAll, type Card } from '@/lib/globeset/cards';
import {
  applySolverStep,
  createRun,
  dealForDate,
  dealFromSeed,
  recordDeadEnd,
  scoreRun,
  submitSelection,
  summarise,
  takeHint,
  type RunState,
} from '@/lib/globeset/game';
import { streakFrom, type GlobeSetStats } from '@/lib/globeset/persistence';
import { generateGlobeSetShare } from '@/lib/globeset/share';
import { findSmallestGlobeSet, selectionIsViable } from '@/lib/globeset/solver';

interface Play {
  dateKey: string;
  number: number;
  run: RunState | null;
  selected: Card[];
  hinted: Card[];
  solverFrom: number | null;
  stats: GlobeSetStats | null;
  points: number | null;
  streak: number | null;
  share: string | null;
}

function toggle(run: RunState, selected: Card[], card: Card, at: number): [RunState, Card[]] {
  const current = selected.filter((c) => run.board.includes(c));
  const next = current.includes(card) ? current.filter((c) => c !== card) : [...current, card];
  if (next.length > 0 && xorAll(next) === 0) {
    const result = submitSelection(
      run,
      next.map((c) => run.board.indexOf(c)),
      at,
    );
    if (result.outcome === 'accepted') return [result.state, []];
  }
  const at_ = (cards: Card[]) => cards.map((c) => run.board.indexOf(c));
  const was = current.length === 0 || selectionIsViable(run.board, at_(current));
  const is = next.length === 0 || selectionIsViable(run.board, at_(next));
  return [was && !is ? recordDeadEnd(run) : run, next];
}

/** `recordCompletion`, without the storage it keeps to. */
function record(stats: GlobeSetStats, dateKey: string, seconds: number, sets: number, solved: boolean): GlobeSetStats {
  const dates = new Set(stats.playedDates);
  const first = !dates.has(dateKey);
  dates.add(dateKey);
  const best = stats.bestSeconds;
  return {
    v: 1,
    runs: stats.runs + (first ? 1 : 0),
    bestSeconds: solved || seconds <= 0 ? best : best == null ? seconds : Math.min(best, seconds),
    totalGlobeSets: stats.totalGlobeSets + (first ? sets : 0),
    playedDates: [...dates].sort().slice(-400),
  };
}

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  let state = seed * 2654435761;
  const dice = (n: number) => {
    state = (Math.imul(state ^ (state >>> 13), 1540483477) + 12345) >>> 0;
    return (state >>> 8) % n;
  };
  let play: Play = {
    dateKey: '',
    number: 0,
    run: null,
    selected: [],
    hinted: [],
    solverFrom: null,
    stats: null,
    points: null,
    streak: null,
    share: null,
  };
  yield [play];
  let clock = 0;
  // Two or three days, so that streaks and best times come up.
  let day = new Date(Date.UTC(2026, 3, 1 + dice(700)));
  for (let round = 0; round < 2 + dice(2); round++) {
    const dateKey = day.toISOString().slice(0, 10);
    const number = getPuzzleNumber(new Date(`${dateKey}T00:00:00`));
    play = {
      ...play,
      dateKey,
      number,
      run: createRun(dealForDate(dateKey), BOARD_SIZE),
      selected: [],
      hinted: [],
      solverFrom: null,
      points: null,
      streak: null,
      share: null,
    };
    yield [{ deal: { dateKey, number } }, play];
    if (dice(10) === 0) {
      const room = dice(0xffffff) * 251;
      play = { ...play, run: createRun(dealFromSeed(room), BOARD_SIZE) };
      yield [{ race: room }, play];
    }
    const solverAt = dice(4) === 0 ? dice(12) : 99;
    const careless = dice(4);
    while (play.run!.status !== 'complete') {
      const run = play.run!;
      clock += dice(9000);
      if (run.found.length >= solverAt) {
        const indices = findSmallestGlobeSet(run.board)!;
        play = {
          ...play,
          run: applySolverStep(run, indices, clock),
          solverFrom: play.solverFrom ?? run.found.length,
          selected: [],
          hinted: [],
        };
        yield [{ solve: { at: clock } }, play];
        continue;
      }
      const roll = dice(100);
      if (roll < 3) {
        const indices = findSmallestGlobeSet(run.board)!;
        const reveal = Math.min(indices.length, play.hinted.length + 1);
        play = { ...play, run: takeHint(run), hinted: indices.slice(0, reveal).map((i) => run.board[i]!) };
        yield ['hint', play];
      } else if (roll < 8) {
        // A blind submission: places that may be wrong, twice or off the board.
        const indices = Array.from({ length: dice(5) }, () => dice(BOARD_SIZE + 1));
        const result = submitSelection(run, indices, clock);
        const changed = result.outcome === 'accepted' || result.state.misses !== run.misses;
        if (changed) play = { ...play, run: result.state };
        yield [{ submit: { indices, at: clock } }, changed ? play : null];
      } else {
        // Mostly towards the smallest GlobeSet, sometimes at any card.
        const want = findSmallestGlobeSet(run.board)!.map((i) => run.board[i]!);
        const wrong = play.selected.filter((c) => run.board.includes(c) && !want.includes(c));
        const card =
          dice(10) < careless ? run.board[dice(run.board.length)]! : (wrong[0] ?? want.find((c) => !play.selected.includes(c))!);
        const [next, selected] = toggle(run, play.selected, card, clock);
        play = { ...play, run: next, selected, hinted: next.found.length > run.found.length ? [] : play.hinted };
        yield [{ toggle: { card, at: clock } }, play];
      }
    }
    const seconds = dice(8) === 0 ? dice(8000) : dice(700);
    const today = dice(5) === 0 ? new Date(day.getTime() + 86400000).toISOString().slice(0, 10) : dateKey;
    const summary = summarise(play.run!, dateKey, number, seconds);
    const stats = record(
      play.stats ?? { v: 1, runs: 0, bestSeconds: null, totalGlobeSets: 0, playedDates: [] },
      dateKey,
      summary.timeSeconds,
      summary.sizes.length,
      summary.solverUsed,
    );
    const streak = streakFrom(stats.playedDates, today);
    const share = generateGlobeSetShare(summary, { streak, solverFrom: play.solverFrom ?? undefined });
    play = { ...play, stats, points: scoreRun(summary), streak, share };
    yield [{ finish: { seconds, today } }, play];
    day = new Date(day.getTime() + (dice(3) === 0 ? 2 : 1) * 86400000);
  }
}
