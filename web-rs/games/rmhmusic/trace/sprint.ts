/**
 * Sight reading as the TypeScript has it, for the Rust to repeat (`tests/sprint.rs`):
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/rmhmusic/trace/sprint.ts [games]
 *
 * Writes `tests/data/sprint.jsonl`: the Daily challenge of many dates on every instrument, freeplay dealing with and
 * without a memory, seeded runs of the machine event by event, the wrong-answer view, the reviews a run posts and the
 * bodies the real saver sends.
 */
import { writeFileSync } from 'node:fs';
import { mulberry32 } from '@/lib/core/rng';
import { dealRun } from '@/lib/rmhmusic/learn/sprint/deal';
import { dailyRun, dailySeed, makeRun, promptMidis, utcDate } from '@/lib/rmhmusic/learn/sprint/generate';
import { DAILY_PROMPTS_PER_LEVEL, FREEPLAY_PROMPTS, SPRINT_LEVELS } from '@/lib/rmhmusic/learn/sprint/levels';
import { initial, step, type SprintEvent, type SprintState } from '@/lib/rmhmusic/learn/sprint/machine';
import { sprintMiss } from '@/lib/rmhmusic/learn/sprint/miss';
import { dailyStreak } from '@/lib/rmhmusic/learn/sprint/record';
import { itemIdOf, reviewsOfRun } from '@/lib/rmhmusic/learn/sprint/reviews';
import { createApiSaver } from '@/lib/rmhmusic/learn/sprint/saver';
import { activityDurationMs, beginActivity } from '@/lib/rmhmusic/learn/activity-clock';

const lines: string[] = [];
const out = (row: unknown) => lines.push(JSON.stringify(row));

const INSTRUMENTS = ['piano', 'guitar', 'voice'] as const;
const RANGES = [undefined, 'soprano', 'alto', 'tenor', 'bass'] as const;
const LEVELS = SPRINT_LEVELS.map((l) => l.id);
const games = Number(process.argv[2] ?? 36);

// The Daily challenge: a date deals one run for everyone on an instrument.
for (let i = 0; i < 40; i++) {
  const date = utcDate(Date.UTC(2026, 0, 1) + i * 86_400_000 * 41);
  const instrument = INSTRUMENTS[i % 3];
  const range = RANGES[i % 5];
  const prompts = dailyRun(date, instrument, range);
  out({
    t: 'daily',
    date,
    instrument,
    range: range ?? null,
    seed: dailySeed(date),
    prompts,
    targets: prompts.map((p) => promptMidis(p, instrument)),
    ids: prompts.map(itemIdOf),
  });
}
for (const now of [0, 1_798_761_599_999, 1_798_761_600_000, 1_835_000_000_123])
  out({ t: 'date', now, date: utcDate(now) });

// Freeplay dealing, with and without stored cards.
for (let seed = 1; seed <= 80; seed++) {
  const dice = mulberry32(seed * 31 + 5);
  const level = LEVELS[seed % LEVELS.length]!;
  const instrument = INSTRUMENTS[seed % 3];
  const range = RANGES[seed % 5];
  const count = seed % 7 === 0 ? DAILY_PROMPTS_PER_LEVEL : FREEPLAY_PROMPTS;
  const now = 1_800_000_000_000;
  const rows =
    seed % 4 === 0
      ? []
      : makeRun(level, 30, mulberry32(seed + 1000), instrument, range).flatMap((p) => {
          const cardId = itemIdOf(p);
          if (!cardId || dice() < 0.4) return [];
          return [
            {
              cardId,
              due: new Date(now + Math.floor((dice() - 0.7) * 10) * 86_400_000).toISOString(),
              lastReviewAt: dice() < 0.1 ? null : new Date(now - Math.floor(dice() * 20) * 86_400_000).toISOString(),
              stability: 1 + Math.floor(dice() * 30),
              difficulty: 1 + Math.floor(dice() * 9),
              reps: dice() < 0.2 ? 0 : 1 + Math.floor(dice() * 5),
              lapses: Math.floor(dice() * 3),
            },
          ];
        });
  out({
    t: 'deal',
    seed,
    level,
    instrument,
    range: range ?? null,
    count,
    now,
    rows,
    prompts: dealRun(level, count, mulberry32(seed), instrument, range, rows, now),
  });
}

/** An event as Rust reads it: its note events say `on`. */
function asRust(e: SprintEvent): unknown {
  if (e.type !== 'note') return e;
  const { type, midi, time, source } = e.note;
  const sources = { mic: 'Mic', midi: 'Midi', keys: 'Keys', screen: 'Screen' } as const;
  return { type: 'note', note: { on: type === 'on', midi, velocity: 1, time, source: sources[source], cents: null } };
}

/** The state without what only `start` and `again` set. */
function thin(s: SprintState) {
  const { prompts: _p, targets: _t, results, ...rest } = s;
  return { ...rest, answered: results.length, last: results.at(-1) ?? null };
}

let bodies: string[] = [];
let answer: unknown = {};
globalThis.fetch = (async (_url: unknown, init?: { body?: unknown }) => {
  if (typeof init?.body === 'string') bodies.push(init.body);
  return new Response(JSON.stringify(answer), { status: 200, headers: { 'content-type': 'application/json' } });
}) as typeof fetch;

async function main() {
  for (let seed = 1; seed <= games; seed++) {
    const dice = mulberry32(seed * 7919);
    const int = (n: number) => Math.floor(dice() * n);
    const mode = seed % 3 === 0 ? 'daily' : 'freeplay';
    const level = LEVELS[seed % LEVELS.length]!;
    const instrument = INSTRUMENTS[seed % 4 === 0 ? 1 : seed % 11 === 0 ? 2 : 0];
    const source = (['midi', 'screen', 'keys', 'mic'] as const)[seed % 4];
    const learning = seed % 5 === 1;
    const scored = mode === 'daily' ? seed % 2 === 0 : !learning;
    const deal = () =>
      mode === 'daily'
        ? dailyRun('2026-12-30', instrument)
        : makeRun(level, 8, mulberry32(seed * 100 + int(50)), instrument);
    const prompts = deal();
    const mic = source === 'mic' || instrument === 'voice';
    let state = initial({ prompts, mode, scored, mic, instrument, learning });
    const start = { prompts, mode, scored, mic, instrument, learning, state };
    const steps: unknown[] = [];
    let time = 1000;
    let queue: SprintEvent[] = [];
    const note = (midi: number, at: number, type: 'on' | 'off' = 'on'): SprintEvent => ({
      type: 'note',
      note: { type, midi, time: at, source },
    });
    const wise = (): SprintEvent => {
      if (queue.length) return queue.shift()!;
      time += 40 + Math.floor(dice() * 3600) / 4;
      switch (state.kind) {
        case 'ready':
          return { type: 'start' };
        case 'countdown':
          return { type: 'tick' };
        case 'asking': {
          if (state.shownAt === null) return { type: 'shown', at: time };
          if (state.windowAt !== null && dice() < 0.6) {
            time = Math.max(time, state.windowAt) + 700;
            return { type: 'close', at: time };
          }
          const target = state.targets[state.index]!;
          const p = state.prompts[state.index]!;
          const shift = () => (source === 'midi' ? (dice() < 0.1 ? 12 : 0) : [0, 0, 12, -12][int(4)]!);
          const wrong = () => dice() < 0.25;
          if (p.kind === 'chord') {
            const notes = target.map((m) => m + shift());
            if (wrong()) notes[int(notes.length)]! += 1 + int(2);
            if (dice() < 0.15) notes.pop();
            if (dice() < 0.1) notes.splice(1);
            if (dice() < 0.2) notes.reverse();
            queue = notes.map((m, i) => note(m, time + i * 30));
            time += 200;
            return queue.shift()!;
          }
          const want = target[p.kind === 'bar' ? state.got.length : 0]!;
          return note(wrong() ? want + 1 + int(13) : want + shift(), time);
        }
        case 'feedback':
          return { type: 'next' };
        case 'saving':
          return {
            type: 'answered',
            attempt: state.attempt,
            outcome: (['saved', 'unauthorized', 'failed', 'invalid', 'unsaved', 'already-scored', 'failed'] as const)[
              int(7)
            ]!,
          };
        case 'failed':
          return dice() < 0.7 ? { type: 'retry' } : { type: 'again', prompts: deal() };
        default:
          return { type: 'again', prompts: deal() };
      }
    };
    const blind = (): SprintEvent => {
      const all: SprintEvent[] = [
        { type: 'start' },
        { type: 'tick' },
        { type: 'shown', at: time },
        { type: 'resume' },
        { type: 'next' },
        { type: 'retry' },
        { type: 'close', at: time },
        { type: 'close', at: time + 1000 },
        { type: 'input', mic: dice() < 0.5 },
        { type: 'answered', attempt: int(3), outcome: 'saved' },
        note(48 + int(36), time - 5000),
        note(48 + int(36), time, dice() < 0.5 ? 'on' : 'off'),
        { type: 'again', prompts: deal() },
      ];
      return all[int(all.length)]!;
    };
    let ends = 0;
    for (let n = 0; n < 500 && ends < 2; n++) {
      const event = dice() < 0.1 ? blind() : wise();
      const before = state;
      const r = step(state, event);
      state = r.state;
      const whole = event.type === 'again' && state !== before;
      steps.push([asRust(event), whole ? state : thin(state), r.effects]);
      if (state !== before && state.kind === 'complete') ends++;
      if (state !== before && state.kind === 'saved') ends++;
      if (state !== before && state.kind === 'feedback' && !(state.right ?? state.result.correct)) {
        const prompt = state.prompts[state.index]!;
        const targets = state.targets[state.index]!;
        const exact = source === 'midi';
        out({
          t: 'miss',
          prompt,
          targets,
          played: state.played,
          instrument,
          exact,
          view: sprintMiss({ prompt, targets, played: state.played, instrument, exact }),
        });
      }
    }
    out({ t: 'game', seed, ...start, steps });
    // What a finished run posts.
    if (state.results.length > 0) {
      out({
        t: 'reviews',
        prompts: state.prompts,
        results: state.results,
        reviews: reviewsOfRun(state.prompts, state.results),
      });
      const saver = createApiSaver();
      for (const started of [null, 500]) {
        bodies = [];
        const clock = performance.now.bind(performance);
        performance.now = () => 500 + 61_234.5;
        if (started !== null) beginActivity(started);
        const durationMs = activityDurationMs() ?? null;
        const summary = (state as { summary?: never }).summary!;
        answer = { outcome: 'saved', best: { level, bestScore: 1, bestAvgMs: null } };
        await saver.saveFreeplay({ level, summary, results: state.results });
        if (started !== null) beginActivity(started);
        answer = { outcome: 'saved' };
        await saver.saveDaily({ date: '2026-12-30', summary, results: state.results });
        await saver.startDaily('2026-12-30');
        performance.now = clock;
        if (bodies.length !== 3) throw new Error(`the saver sent ${bodies.length} bodies`);
        out({
          t: 'sent',
          level,
          durationMs,
          results: state.results,
          bodies: bodies.map((b) => JSON.parse(b)),
        });
      }
    }
  }

  for (let seed = 0; seed < 40; seed++) {
    const dice = mulberry32(seed + 77);
    const today = '2026-03-03';
    const dates = Array.from({ length: Math.floor(dice() * 8) }, () =>
      utcDate(Date.parse(`${today}T00:00:00Z`) - Math.floor(dice() * 8) * 86_400_000),
    );
    out({ t: 'streak', dates, today, streak: dailyStreak(dates, today) });
  }

  writeFileSync(new URL('../tests/data/sprint.jsonl', import.meta.url), `${lines.join('\n')}\n`);
  console.log(`${lines.length} cases`);
}

void main();
