/**
 * What `lib/rmhmusic/history.ts` says for made-up logs, for `tests/history.rs`:
 *
 *   pnpm exec tsx web-rs/games/rmhmusic/trace/history.ts
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { addDays } from '@/lib/calendar/tz';
import { goalMetDays, heatDays, weekBounds, weekDays, weekMinutes, type PracticeDay } from '@/lib/rmhmusic/history';

let seed = 7;
const random = (n: number) => {
  seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
  return (seed >>> 8) % n;
};

const cases = Array.from({ length: 40 }, (_, i) => {
  // Across leap days, year ends and century rules.
  const today = addDays(['2023-12-28', '2024-02-26', '2000-02-27', '2100-02-27', '2026-10-30'][i % 5]!, random(9));
  const firstDay = random(7);
  const days: PracticeDay[] = [];
  for (let back = 12; back >= 0; back--) {
    if (random(3) === 0) continue;
    days.push({ date: addDays(today, -back), minutes: random(3) === 0 ? 0 : random(90), count: random(5) });
  }
  const dailyGoal = random(4);
  const week = weekBounds(Date.parse(`${today}T12:00:00Z`), 'UTC', firstDay);
  return {
    today,
    firstDay,
    dailyGoal,
    days,
    week: { start: week.start, end: week.end, days: week.days },
    minutes: weekMinutes(days, week),
    goal: goalMetDays(days, week, dailyGoal, today),
    weekDays: weekDays(days, week),
    heat: heatDays(days, today, 14).map((d) => [d.date, d.count]),
  };
});

writeFileSync(join(import.meta.dirname, '../tests/data/history.json'), `${JSON.stringify(cases)}\n`);
