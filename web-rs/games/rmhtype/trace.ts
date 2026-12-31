/**
 * Runs typed through the TypeScript of RMHType, for the Rust one to repeat (`scripts/web-rs/traces.ts`). One seed in
 * four each: a run typed key by key with Backspace (lessons, the daily); a field that is edited, as the solo and room
 * pages count it; the drills of every layout's course; and texts, days, results and ghosts.
 */
import { dayKey, isoDay, shiftDay } from "@/lib/rmhtype/daily";
import { buildSamples, ghostPositionAt } from "@/lib/rmhtype/ghost";
import {
  createKeyStatAccumulator,
  TYPING_LAYOUTS,
} from "@/lib/rmhtype/keystats";
import {
  baseKeyOn,
  fingerForOn,
  shiftFingerForOn,
} from "@/lib/rmhtype/layouts";
import {
  courseFor,
  drillFor,
  lessonById,
  recommendedNext,
  starsFor,
  unitsFor,
} from "@/lib/rmhtype/lessons";
import { buildKeyStatsBody } from "@/lib/rmhtype/record-keystats";
import { formatDailyResult, formatSoloResult } from "@/lib/rmhtype/result-text";
import {
  autoIndent,
  backspaceIndent,
  CODE_SNIPPETS,
} from "@/lib/rmhtype/sources";
import { normaliseTextBody, normaliseTextTitle } from "@/lib/rmhtype/texts";
import { createTypingRun } from "@/lib/rmhtype/typing-run";

function dice(seed: number) {
  let s = seed >>> 0 || 1;
  const next = () => {
    s ^= s << 13;
    s >>>= 0;
    s ^= s >>> 17;
    s ^= s << 5;
    s >>>= 0;
    return s / 4294967296;
  };
  const below = (n: number) => Math.floor(next() * n);
  const pick = <T>(items: ArrayLike<T>) => items[below(items.length)]!;
  return { next, below, pick };
}

const TEXTS = [
  "The quick brown fox jumps over the lazy dog.",
  'fj fj dk; A: "Sl" (go) 12-34?',
  "l'été à côté, déjà; où ça?",
  "aaaa bbbb",
  ...CODE_SNIPPETS.slice(0, 4).map((s) => s.text),
];
const STRAY = ["x", "e", " ", ";", "A", "é", "\t", "7", "!", "🙂"];
// Quarters of a millisecond: exact in binary, so that reading the JSON back changes nothing.
// Without a character of two units: a slice through one is no string Rust can hold, and no browser makes it.
const HALVABLE = STRAY.filter((c) => c.length === 1);
const gap = (r: ReturnType<typeof dice>) =>
  r.next() < 0.05
    ? 2000 + r.below(5000)
    : r.next() < 0.1
      ? 0
      : r.below(1600) / 4;

function* run(seed: number) {
  const r = dice(seed);
  const text = r.pick(TEXTS);
  const typing = createTypingRun(text);
  const acts: unknown[] = [];
  const state = () => {
    const result = typing.result();
    return {
      kind: "run",
      text,
      acts: [...acts],
      result,
      typed: typing.typed(),
      done: typing.done(),
      body:
        buildKeyStatsBody({
          enabled: true,
          finished: true,
          aggregates: result.keyStats,
          layout: "dvorak",
        }) ?? undefined,
    };
  };
  yield [state()] as [unknown];
  let at = r.below(1000);
  for (let i = 0; i < 120 && !typing.done(); i++) {
    at += gap(r);
    let act: { key?: string; at: number };
    if (r.next() < 0.1) {
      typing.backspace(at);
      act = { at };
    } else {
      const expected = [...text.slice(typing.typed().length)][0] ?? "a";
      const key = r.next() < 0.85 ? expected : r.pick(STRAY);
      typing.type(key, at);
      act = { key, at };
    }
    acts.push(act);
    yield [act, state()] as [unknown, unknown];
  }
}

/** `RmhTypeSoloPage.handleTyping`, step for step. */
function* field(seed: number) {
  const r = dice(seed * 7);
  const passage = r.next() < 0.5 ? r.pick(CODE_SNIPPETS).text : r.pick(TEXTS);
  const codeLike = passage.includes("\n");
  const runStart = 1_800_000_000_000;
  let typed = "";
  let start: number | null = null;
  let lastKey: number | null = null;
  let finished = false;
  const marks: [number, number][] = [];
  const stats = createKeyStatAccumulator();
  let out: Record<string, unknown> = {};
  const acts: unknown[] = [];
  const state = () => ({
    kind: "field",
    text: passage,
    acts: [...acts],
    typed,
    finished,
    ...out,
  });
  yield [state()] as [unknown];
  let date = runStart + r.below(3000);
  let now = 100;
  for (let i = 0; i < 160 && !finished; i++) {
    const step = Math.round(gap(r));
    date += step;
    now += step + r.below(4) / 4;
    let value = typed;
    const roll = r.next();
    if (roll < 0.1) value = typed.slice(0, -1);
    else if (roll < 0.13)
      value =
        typed + passage.slice(typed.length, typed.length + 2 + r.below(6));
    else if (roll < 0.16)
      value = typed.slice(0, r.below(typed.length + 1)) + r.pick(HALVABLE);
    else
      value =
        typed +
        (r.next() < 0.88 ? (passage[typed.length] ?? "a") : r.pick(HALVABLE));
    const act = { value, now, date };
    if (codeLike) {
      value = backspaceIndent(passage, typed, value);
      value = autoIndent(passage, value);
    }
    if (!start) start = date;
    if (value.length === typed.length + 1 && value.startsWith(typed)) {
      const expected = passage.charAt(typed.length);
      stats.record(
        expected,
        lastKey === null ? 0 : now - lastKey,
        value.charAt(value.length - 1) === expected,
      );
    }
    lastKey = now;
    typed = value;
    const elapsed = date - runStart;
    marks.push([elapsed, value.length]);
    const errors = [...value].filter((c, i) => c !== passage[i]).length;
    out = { position: value.length, errors };
    if (value.length >= passage.length) {
      finished = true;
      const timeMs = Math.max(1, date - (start ?? date));
      const correct = value.length - errors;
      out = {
        ...out,
        samples: buildSamples(marks, elapsed),
        stats: stats.snapshot(),
        wpm: Math.min(
          300,
          Math.round((correct / 5 / (timeMs / 60000)) * 10) / 10,
        ),
        accuracy: Math.round((correct / Math.max(1, value.length)) * 1000) / 10,
        timeMs,
      };
    }
    acts.push(act);
    yield [act, state()] as [unknown, unknown];
  }
}

function* drill(seed: number) {
  const r = dice(seed * 13);
  const acts: unknown[] = [];
  yield [{ kind: "drill", acts: [] }] as [unknown];
  for (let i = 0; i < 12; i++) {
    const layout = r.pick(TYPING_LAYOUTS);
    const lesson = r.pick(courseFor(layout));
    const done = [
      ...new Set(
        unitsFor(layout)
          .flatMap((u) => u.lessonIds)
          .slice(0, r.below(30)),
      ),
    ];
    const act = {
      lesson: lesson.id,
      seed: r.below(0x100000000),
      wpm: r.below(40),
      accuracy: 85 + r.below(16),
      done,
    };
    acts.push(act);
    const text = drillFor(lesson, act.seed);
    const chars = [...new Set(text)].slice(0, 12);
    const stars = new Map(
      [...done].map((id) => [id, { stars: 1 + (id.length % 3) }]),
    );
    yield [
      act,
      {
        kind: "drill",
        acts: [...acts],
        drill: text,
        keys: chars.map((c) => [
          baseKeyOn(layout, c),
          fingerForOn(layout, c),
          shiftFingerForOn(layout, c),
        ]),
        stars: starsFor(act.wpm, act.accuracy, lessonById(lesson.id)!),
        next: recommendedNext(stars, layout),
      },
    ] as [unknown, unknown];
  }
}

const PIECES = [
  " ",
  " ",
  "\n",
  "\t",
  "\r\n",
  "a",
  "word",
  "é",
  "\u00a0",
  "\u2028",
  "\u202e",
  "\u0007",
  "\u000b",
  "🙂",
  "x".repeat(30),
];

function* misc(seed: number) {
  const r = dice(seed * 31);
  const acts: unknown[] = [];
  yield [{ kind: "misc", acts: [] }] as [unknown];
  for (let i = 0; i < 40; i++) {
    const act = {
      raw: Array.from({ length: r.below(i % 9 === 0 ? 220 : 14) }, () =>
        r.next() < 0.9 ? r.pick(PIECES.slice(0, 9)) : r.pick(PIECES),
      ).join(""),
      wpm: r.below(3000) / 10,
      accuracy: r.below(1001) / 10,
      ms: r.below(200000),
      day: dayKey(new Date(r.below(2_000_000_000) * 1000)),
      by: r.below(900) - 450,
      samples: Array.from({ length: r.below(8) }, (_, k) => k * 5),
      // Sixteenths of a step: the place between two samples is then exact in binary.
      elapsed: r.below(40) * 62.5 - 125,
    };
    acts.push(act);
    const title = normaliseTextTitle(act.raw);
    const body = normaliseTextBody(act.raw);
    yield [
      act,
      {
        kind: "misc",
        acts: [...acts],
        title: title.ok ? title.value : title.problem,
        cleaned: body.ok ? body.value : body.problem,
        day: shiftDay(act.day, act.by),
        iso: isoDay(act.day),
        solo: formatSoloResult({
          wpm: act.wpm,
          accuracy: act.accuracy,
          timeMs: act.ms,
        }),
        daily: formatDailyResult({
          day: isoDay(act.day),
          wpm: act.wpm,
          accuracy: act.accuracy,
        }),
        ghost: ghostPositionAt(act.samples, act.elapsed),
      },
    ] as [unknown, unknown];
  }
}

export const trace = (seed: number) =>
  [misc, run, field, drill][seed % 4]!(seed);
