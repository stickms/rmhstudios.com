/**
 * What the TypeScript answers, for `tests/core.rs` to hold the Rust to: theory, scoring, FSRS, the decks and the
 * generators, and the drawings' sums.
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/rmhmusic/trace/core.ts
 */
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import * as chords from "@/lib/rmhmusic/learn/theory/chords";
import { clefStep, ledgerSteps } from "@/lib/rmhmusic/learn/theory/clef";
import {
  naturalsInFrets,
  positionsOf,
} from "@/lib/rmhmusic/learn/theory/fretboard";
import { intervalOf } from "@/lib/rmhmusic/learn/theory/intervals";
import * as keys from "@/lib/rmhmusic/learn/theory/key-signatures";
import * as rhythm from "@/lib/rmhmusic/learn/theory/rhythm";
import * as scales from "@/lib/rmhmusic/learn/theory/scales";
import * as si from "@/lib/rmhmusic/learn/theory/staff-intervals";
import { onsetScore } from "@/lib/rmhmusic/learn/scoring/onsets";
import { pitchPoints, pitchVerdict } from "@/lib/rmhmusic/learn/scoring/pitch";
import {
  scoreFrom,
  scoreFromPoints,
  starsFor,
} from "@/lib/rmhmusic/learn/scoring/stars";
import {
  effectiveLatencyMs,
  tapScore,
} from "@/lib/rmhmusic/learn/scoring/timing";
import { describeItem, buildInsights } from "@/lib/rmhmusic/learn/srs/insights";
import { itemFamily } from "@/lib/rmhmusic/learn/srs/items";
import {
  isDue,
  newCard,
  recallChance,
  review,
  type Grade,
} from "@/lib/rmhmusic/learn/srs/schedule";
import {
  buildSession,
  deckCards,
  DECKS,
} from "@/lib/rmhmusic/learn/content/decks";
import {
  getLesson,
  needsVoiceRange,
  pathFor,
} from "@/lib/rmhmusic/learn/content/path";
import * as practice from "@/lib/rmhmusic/learn/content/practice";
import { RHYTHM_READING_LESSONS } from "@/lib/rmhmusic/learn/content/rhythm-patterns";
import { isPlayable } from "@/lib/rmhmusic/learn/content/routing";
import { buildToday } from "@/lib/rmhmusic/learn/content/today";
import { medianOffset } from "@/lib/rmhmusic/learn/calibration";
import { buildEarSession } from "@/lib/rmhmusic/learn/ear-review";
import * as grand from "@/lib/rmhmusic/learn/grand-staff-layout";
import {
  buildIntervalSession,
  intervalReviews,
} from "@/lib/rmhmusic/learn/interval-review";
import {
  octaveShowing,
  whiteKeysFor,
} from "@/lib/rmhmusic/learn/keyboard-layout";
import { landmarkHint } from "@/lib/rmhmusic/learn/landmarks";
import { liveStaffLayout } from "@/lib/rmhmusic/learn/live-staff-layout";
import { describeMiss, type MissAnswer } from "@/lib/rmhmusic/learn/miss";
import * as card from "@/lib/rmhmusic/learn/staff-card-layout";

let seed = 7;
/** mulberry32, as `kit::js::mulberry32`. */
function random(): number {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t ^= t + Math.imul(t ^ (t >>> 7), 61 | t);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const int = (low: number, high: number) =>
  low + Math.floor(random() * (high - low + 1));
const pick = <T>(xs: readonly T[]): T => xs[int(0, xs.length - 1)]!;
const many = <T>(n: number, f: (i: number) => T): T[] =>
  Array.from({ length: n }, (_, i) => f(i));

const lines: string[] = [];
/** One case: the function, what it was given, and what it said. */
const say = (f: string, given: unknown, out: unknown) =>
  lines.push(JSON.stringify([f, given, out ?? null]));

const clefs = ["treble", "bass"] as const;
const grades: Grade[] = ["again", "hard", "good", "easy"];

for (let i = 0; i < 40; i++) {
  const [a, b] = [int(40, 80), int(40, 80)];
  say("intervalOf", [a, b], intervalOf(a, b));
}
for (const clef of clefs) {
  say(
    "clefSteps",
    [clef],
    many(49, (i) => clefStep(clef, 36 + i)),
  );
}
say(
  "ledgerSteps",
  [],
  many(61, (i) => ledgerSteps(i - 30)),
);
for (let m = 38; m < 90; m += 3)
  say(
    "positionsOf",
    [m, 24],
    positionsOf(m, 24).map((p) => [p.string, p.fret]),
  );
say("naturalsInFrets", [5], naturalsInFrets(5));
for (const tonic of [...scales.MAJOR_TONICS, ...scales.MINOR_TONICS]) {
  for (const kind of ["major", "natural-minor", "harmonic-minor"] as const) {
    say(
      "scale",
      [scales.noteId(tonic), kind],
      scales.scaleRun(tonic, kind).map(scales.noteGlyphs),
    );
  }
}
for (const key of [...keys.MAJOR_KEYS, ...keys.MINOR_KEYS]) {
  const sig = keys.keySignature(key);
  say("key", [scales.noteId(key.tonic), key.mode], {
    id: keys.keyId(key),
    accidental: sig.accidental,
    count: sig.count,
    letters: keys.signatureLetters(sig),
    treble: keys.signaturePositions(sig, "treble"),
    bass: keys.signaturePositions(sig, "bass"),
    relative: keys.keyId(keys.relativeKey(key)),
  });
}
for (let i = 0; i < 150; i++) {
  const root = int(36, 72);
  const notes =
    random() < 0.7
      ? chords
          .chordNotes(root, pick(chords.CHORD_QUALITIES))
          .map((n) => n + 12 * int(-1, 1))
      : many(int(1, 4), () => int(48, 72));
  const rootPc =
    random() < 0.5 ? undefined : random() < 0.8 ? root % 12 : int(0, 11);
  say("chord", [notes, rootPc ?? null], {
    quality: chords.chordQuality(notes),
    inversion: chords.inversionOf(notes, rootPc),
    attempt: chords.isChordAttempt(notes),
  });
}
for (const t of chords.triadsOf(chords.CHORD_QUALITIES)) {
  const spelled = chords.spellTriad(t.root, t.quality);
  say(
    "triad",
    [scales.noteId(t.root), t.quality],
    [spelled.map(scales.noteGlyphs), chords.hasDoubleAccidental(spelled)],
  );
}
for (const lesson of RHYTHM_READING_LESSONS) {
  lesson.patterns.forEach((p, i) => {
    say("rhythm", [lesson.id, i], {
      problem: rhythm.patternProblem(p) !== null,
      sounds: rhythm.soundEvents(p).map((e) => [e.start, e.end, e.notes]),
      onsets: rhythm.onsetTimesMs(p, 72, 100),
      beams: rhythm.beamGroups(p),
      words: rhythm
        .describeBar(p)
        .map((w) => [w.value, w.dotted, w.rest, w.count, w.tied]),
    });
  });
}

const names = [...si.SIZE_NAMES, ...si.QUALITY_NAMES];
const note = (n: si.IntervalNote) => [n.written, n.accidental];
for (const clef of clefs)
  for (const name of names)
    for (const direction of ["up", "down"] as const) {
      const all = si.spellings(clef, name, direction, true);
      say(
        "spellings",
        [clef, name, direction],
        [
          all.length,
          all.map((s) => [...note(s.first), ...note(s.second)]).slice(0, 4),
        ],
      );
    }
for (let i = 0; i < 80; i++) {
  const id = pick(si.STAFF_INTERVAL_LESSON_IDS);
  const lesson = si.staffIntervalLesson(id)!;
  const [name, direction, clef] = [
    pick(lesson.pool),
    pick(lesson.directions),
    pick(lesson.clefs),
  ];
  const s = pick(si.spellings(clef, name, direction, lesson.accidentals));
  const q: si.IntervalQuestion = { clef, ...s, direction, answer: name };
  const said = pick(names);
  say("implied", [clef, name, direction, note(s.first), note(s.second), said], {
    second: note(si.impliedSecond(q, said)),
    miss: si.describeIntervalMiss(name, said),
  });
}

for (let i = 0; i < 80; i++) {
  const beats = many(int(1, 6), (k) => 1000 + k * int(300, 700));
  const taps = many(int(0, 9), () => int(700, 4500) + random());
  const latency = pick([0, 40, -30, 900, int(-100, 100)]);
  say("tap", [beats, taps, latency], tapScore(beats, taps, latency));
  const o = onsetScore(beats, taps, latency);
  say("onset", [beats, taps, latency], {
    score: o.score,
    notes: o.notes.map((n) => [n.state, n.offsetMs, n.points]),
    counts: [o.hits, o.early, o.late, o.missed],
    extras: o.extras,
  });
}
for (const v of [0, 40, -40, 700, -700, 1])
  say("latency", [v], effectiveLatencyMs(v));
for (let i = 0; i < 150; i++) {
  const target = int(48, 72);
  const played = {
    midi: target + pick([0, 0, 1, -1, 12, -12, 3]),
    cents: pick([0, int(-60, 60), 9.9, 50, -50]),
  };
  say("pitch", [target, played.midi, played.cents], {
    ...pitchVerdict(target, played),
    points: pitchPoints(target, played),
  });
}
for (let i = 0; i < 60; i++) {
  const [c, t] = [int(-1, 9), int(0, 8)];
  const points = many(int(0, 5), () => int(-20, 120) + 0.5);
  say(
    "stars",
    [c, t, points],
    [
      scoreFrom(c, t),
      scoreFromPoints(points),
      starsFor(scoreFromPoints(points)),
    ],
  );
}

// FSRS: cards reviewed again and again, at all distances.
const cardOut = (s: ReturnType<typeof newCard>) => [
  s.due,
  s.stability,
  s.difficulty,
  s.reps,
  s.lapses,
  s.last,
];
for (let i = 0; i < 32; i++) {
  let now = 1_700_000_000_000 + int(0, 1e9);
  let state = newCard(now);
  const retention = pick([0.9, 0.8, 0.95, 0.86]);
  const steps = many(8, () => {
    now += pick([
      0,
      600_000,
      3_600_000,
      86_400_000 * int(1, 5),
      86_400_000 * int(10, 400),
      -86_400_000 * 3,
    ]);
    const grade = pick(grades);
    state = review(state, grade, now, retention);
    const later = now + 86_400_000 * int(0, 60);
    return [
      grade,
      now,
      later,
      cardOut(state),
      recallChance(state, later),
      isDue(state, later),
    ];
  });
  say("fsrs", [retention], steps);
}

const ids = [
  ...Object.values(DECKS).flatMap((d) => deckCards(d).map((c) => c.id)),
];
for (const deck of Object.values(DECKS)) {
  say(
    "deck",
    [deck.id],
    deckCards(deck).map((c) => [
      c.id,
      c.midi,
      c.written ?? null,
      c.accidental ?? null,
      c.key ?? null,
    ]),
  );
  say(
    "session",
    [deck.id, (seed = int(1, 1e6)), 12],
    buildSession(deck, 12, random).map((c) => c.id),
  );
}
const itemIds = [
  "ear:interval:third",
  "ear:interval:fifth",
  "ear:interval:second",
  "ear:interval:octave",
  "ear:chord:major",
  "ear:chord:minor",
  "ear:chord:augmented",
  "int:up:third",
  "int:down:third",
  "int:up:second",
  "int:down:minor-second",
  "sprint:note:treble:64:0",
  "sprint:note:bass:48:0",
  "sprint:note:treble:65:1",
  "sprint:note:bass:50:-1",
  "sprint:chord:treble:60:major",
];
for (const id of [
  ...itemIds,
  "ear:chord:x",
  "int:left:third",
  "sprint:note:treble:61:0",
  "sprint:note:treble:200:0",
  "treble:66",
]) {
  say("item", [id], { family: itemFamily(id), label: describeItem(id) });
}

const NOW = Date.parse("2026-05-10T12:00:00.000Z");
const rows = (n: number): practice.CardRow[] => {
  const seen = new Set<string>();
  return many(n, () => {
    const cardId = random() < 0.5 ? pick(ids) : pick(itemIds);
    const last = NOW - pick([int(0, 3_600_000), int(0, 86_400_000 * 40)]);
    return {
      cardId,
      due: new Date(
        last + pick([600_000, 86_400_000 * int(1, 30)]),
      ).toISOString(),
      lastReviewAt: random() < 0.05 ? null : new Date(last).toISOString(),
      stability: random() * 30,
      difficulty: 1 + random() * 9,
      reps: int(0, 4),
      lapses: int(0, 2),
    };
  }).filter((r) => !seen.has(r.cardId) && !!seen.add(r.cardId));
};
const lessonIds = [
  ...new Set(
    ["piano", "voice"]
      .flatMap((i) => pathFor(i as "piano").flatMap((u) => u.lessons))
      .map((l) => l.id),
  ),
];
for (let i = 0; i < 11; i++) {
  const some = rows(int(0, 18));
  const instrument = pick(["piano", "guitar", "voice"] as const);
  const range = pick([null, "soprano", "alto", "tenor", "bass"] as const);
  const completed = lessonIds.filter(() => random() < 0.3);
  const newPerDay = pick([0, 3, 10]);
  const s = (seed = int(1, 1e6));
  const remembered = some.map((r) => ({
    cardId: r.cardId,
    state: practice.stateFromRow(r),
  }));
  const decks = practice.practiceDecks(instrument, range, new Set(completed));
  const newLimit = practice.newCardsLeft(some, NOW, newPerDay);
  const dealt = practice.buildPracticeSession(
    remembered,
    decks,
    NOW,
    random,
    10,
    newLimit,
  );
  const progress = completed.map((lessonId) => ({
    lessonId,
    completedAt: new Date(NOW).toISOString(),
  }));
  say("practice", [some, instrument, range, completed, newPerDay, s], {
    decks: decks.map((d) => d.id),
    left: newLimit,
    dealt: dealt.map((c) => c.id),
    weak: practice.buildWeakSession(remembered, NOW, 5).map((c) => c.id),
    available: practice.practiceAvailable(
      some,
      progress,
      NOW,
      instrument,
      range,
      newPerDay,
    ),
  });
  const insights = buildInsights(some, NOW, NOW + 40_000_000);
  const list = (l: typeof insights.weakest) =>
    [l.staff, l.interval, l.ear, l.sprint].map((x) =>
      x.map((s) => [s.cardId, s.recall]),
    );
  const today = buildToday(some, NOW, { newPerDay, instrument });
  say("today", [some, newPerDay, instrument], {
    counts: [
      insights.families.staff,
      insights.families.interval,
      insights.families.ear,
      insights.families.sprint,
    ],
    weakest: list(insights.weakest),
    strongest: list(insights.strongest),
    totalDue: today.totalDue,
    newLeft: today.newLeft,
    ear: today.ear && [today.ear.lessonId, today.ear.due],
    interval: today.interval && [today.interval.lessonId, today.interval.due],
    sprint: today.sprint && [today.sprint.level, today.sprint.due],
  });
}
for (let i = 0; i < 16; i++) {
  const some = rows(int(0, 30)).filter(
    (r) => r.cardId.startsWith("ear:") || r.cardId.startsWith("int:"),
  );
  const kind = pick(["interval", "chord"] as const);
  const pool =
    kind === "interval"
      ? (["second", "third", "fifth", "octave"] as const)
      : (["major", "minor", "augmented"] as const);
  let s = (seed = int(1, 1e6));
  say(
    "ear",
    [some, kind, pool, s],
    buildEarSession(kind, pool, some, NOW, 7, random).map((q) => [
      q.answer,
      q.notes,
    ]),
  );
  const id = pick(si.STAFF_INTERVAL_LESSON_IDS);
  s = seed = int(1, 1e6);
  const questions = buildIntervalSession(
    si.staffIntervalLesson(id)!,
    some,
    NOW,
    8,
    random,
  );
  const answered = questions.map((card) => ({
    card,
    right: random() < 0.7,
    ms: pick([null, 1000, 5000, 20000]),
  }));
  say("interval", [some, id, s], {
    questions: questions.map((q) => [
      q.clef,
      ...note(q.first),
      ...note(q.second),
      q.direction,
      q.answer,
    ]),
    given: answered.map((a) => [a.right, a.ms]),
    reviews: intervalReviews(answered).map((r) => [r.cardId, r.grade]),
  });
}

for (const instrument of ["piano", "guitar", "voice"] as const) {
  say(
    "path",
    [instrument],
    pathFor(instrument).flatMap((u) =>
      u.lessons.map((l) => [
        u.id,
        l.id,
        l.title,
        isPlayable(l),
        needsVoiceRange(getLesson(l.id)),
      ]),
    ),
  );
}

for (let i = 0; i < 70; i++) {
  const target = int(48, 76);
  const answer: MissAnswer = pick<MissAnswer>([
    {
      kind: "letter",
      letter: pick(["A", "B", "C", "D", "E", "F", "G"]),
      accidental: int(-1, 1),
    },
    { kind: "midi", midi: int(40, 84) },
    { kind: "pitch-class", pc: int(0, 11) },
  ]);
  const options = { spell: pick([-1, 1] as const) };
  say(
    "miss",
    [target, answer, options.spell],
    describeMiss(target, answer, options),
  );
}
for (const clef of clefs) {
  say(
    "landmarks",
    [clef],
    many(40, (i) => landmarkHint(clef, 36 + i)).map((h) => [
      h.landmark.id,
      h.direction,
      h.steps,
    ]),
  );
  for (let m = 24; m <= 100; m += 7) {
    const l = liveStaffLayout(m, clef);
    say(
      "live",
      [clef, m],
      [
        l.step,
        l.noteY,
        l.ledgerYs,
        l.sharp,
        l.ottava,
        l.label && [l.label.text, l.label.x, l.label.y, l.label.box.x1],
      ],
    );
  }
  for (let m = 38; m <= 86; m += 4) {
    const g = grand.grandStaffLayout(clef, m);
    say(
      "grand",
      [clef, m],
      [g.step, g.noteY, g.ledgerYs, g.stem.x, g.stem.y1, g.stem.y2],
    );
    const c = card.cardLayout(clef, m, card.CARD_LOW_MIN_STEP);
    say(
      "card",
      [clef, m],
      [c.step, c.noteY, c.ledgerYs, c.stem.x, c.stem.y1, c.stem.y2],
    );
  }
  say(
    "glyph",
    [clef],
    [
      card.CLEF_GLYPHS[clef].path,
      card.CLEF_GLYPHS[clef].dots.map((d) => [d.cx, d.cy, d.r]),
    ],
  );
  for (const key of ["G", "D", "A", "F", "Bb", "Eb"] as const) {
    say(
      "keysig",
      [clef, key],
      card.keySignatureLayout(clef, key).map((s) => [s.kind, s.x, s.y]),
    );
  }
}
say("brace", [], grand.GRAND_BRACE_PATH);
say(
  "spots",
  [],
  many(17, (i) => grand.staffSpot(i - 4)),
);
for (let i = 0; i < 50; i++) {
  const clef = pick(clefs);
  const arrangement = pick(["chord", "bar"] as const);
  const base = int(55, 72);
  const notes = many(int(1, 4), () => ({
    written: pick([base, base + 2, base + 4, base + 7, int(40, 84)]),
    accidental: int(-1, 1) as -1 | 0 | 1,
  }));
  const now = pick([undefined, 0, 1]);
  const l = card.sheetLayout(clef, notes, arrangement, now);
  say(
    "sheet",
    [
      clef,
      notes.map((n) => [n.written, n.accidental]),
      arrangement,
      now ?? null,
    ],
    {
      heads: l.heads.map((h) => [h.x, h.y, h.step]),
      accidentals: l.accidentals.map((a) => [a.x, a.y, a.kind]),
      ledgers: l.ledgers.map((x, n) => card.sheetLedgerLine(x, n)),
      stems: l.stems.map((s) => [s.x, s.y1, s.y2]),
      now: l.now && [l.now.x, l.now.y],
    },
  );
}
for (let i = 0; i < 20; i++) {
  const [x, y] = [
    int(20, 180) + pick([0, 0.125, 0.375]),
    int(0, 90) + pick([0, 0.625]),
  ];
  say(
    "pencil",
    [x, y, i],
    [
      card.ruledLine(i % 5, 4, x),
      card.ledgerLine(y, i, x),
      card.sharpPath(x, y),
      card.flatPath(x, y),
      card.nowMarkPath(x, y),
    ],
  );
}
for (let midi = 36; midi < 100; midi += 3) {
  say(
    "keyboard",
    [midi],
    [
      octaveShowing(midi, 4, 7),
      octaveShowing(midi, 4, 14),
      whiteKeysFor(midi * 9.5),
    ],
  );
}
for (let i = 0; i < 40; i++) {
  const clicks = many(8, (k) => k * 600);
  const taps = many(
    int(2, 9),
    (k) => k * 600 + int(-500, 500) + pick([0, 0.5]),
  );
  say("median", [clicks, taps], medianOffset(clicks, taps));
}

const out = join(import.meta.dirname, "../tests/data/core.jsonl");
writeFileSync(out, `${lines.join("\n")}\n`);
console.log(
  `${lines.length} cases, ${(lines.join("\n").length / 1024).toFixed(0)} KB`,
);
