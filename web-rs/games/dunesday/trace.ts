/**
 * Stored plans, read and planned by the TypeScript, for the Rust engine to repeat (`scripts/web-rs/traces.ts`). Each act
 * is a stored value, often with fields that are wrong, and a day; the state after it is what `hydrateState` made of it
 * and the plan that follows.
 */
import { addDays, buildPlan } from "../../../lib/dunesday/schedule";
import {
  effectiveSettings,
  hydrateState,
  progressOf,
  remainingWork,
} from "../../../lib/dunesday/state";
import { TITLES } from "../../../lib/dunesday/titles";
import type { Trace } from "../../../scripts/web-rs/trace-lines";

function mulberry(seed: number) {
  let a = seed | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function follow(raw: string, today: string) {
  const state = hydrateState(JSON.parse(raw), today);
  const work = remainingWork(state);
  return {
    state,
    plan: buildPlan(work, effectiveSettings(state, today)),
    progress: progressOf(state, today),
  };
}

export const trace: Trace = function* (seed) {
  const r = mulberry(seed);
  const up = (n: number) => Math.floor(r() * n);
  const one = <T>(all: readonly T[]) => all[up(all.length)]!;
  const some = () => TITLES.filter(() => r() < 0.3).map((t) => t.id);
  const day = () => addDays("2026-10-01", up(100));
  const maybe = <T>(value: () => T) =>
    r() < 0.7 ? value() : r() < 0.5 ? undefined : one([null, "x", -5, 9999]);
  const record = <T>(value: () => T) =>
    Object.fromEntries(some().map((id) => [id, value()]));
  yield [follow("{}", "2026-11-01")];
  for (let i = 0; i < 25; i++) {
    const today = day();
    const raw = JSON.stringify({
      settings: {
        startDate: maybe(day),
        deadline: maybe(day),
        mode: maybe(() => one(["pace", "fit"])),
        minutesPerDay: maybe(() => up(600)),
        weekdayWeights: maybe(() => Array.from({ length: 7 }, () => up(3))),
        skipDates: maybe(() => [day(), day(), "no"]),
        overrunPct: maybe(() => up(120)),
        splitFilms: maybe(() => r() < 0.5),
      },
      order: maybe(() => one(["release", "story", "custom"])),
      dunePlacement: maybe(() => one(["end", "start", "mixed"])),
      customOrder: maybe(some),
      included: maybe(() => record(() => r() < 0.6)),
      watched: maybe(() => record(() => (r() < 0.2 ? today : day()))),
      episodesWatched: maybe(() => record(() => up(12))),
      runtimeOverrides: maybe(() =>
        r() < 0.5 ? {} : record(() => 30 + up(400)),
      ),
      customTitles: maybe(() => [
        {
          id: "custom-a",
          title: "Mine",
          minutes: up(300) + 0.4,
          episodes: r() < 0.5 ? up(8) : undefined,
        },
        { id: "other", title: "No", minutes: 1 },
      ]),
      autoReplan: maybe(() => r() < 0.5),
    });
    yield [{ raw, today }, follow(raw, today)];
  }
};
