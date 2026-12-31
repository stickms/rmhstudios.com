/**
 * Plays the lessons' TypeScript machines with random events and writes what each did, for `tests/machines.rs` to repeat
 * in Rust. Questions are dealt by the TypeScript dealers from a seeded generator, so the dealing is compared too.
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/rmhmusic/trace/machines.ts [runs]
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { DECKS, buildSession } from '@/lib/rmhmusic/learn/content/decks';
import { rhythmReadingPatterns } from '@/lib/rmhmusic/learn/content/rhythm-patterns';
import * as calibration from '@/lib/rmhmusic/learn/machines/calibration';
import * as lifecycle from '@/lib/rmhmusic/learn/machines/device-lifecycle';
import * as ear from '@/lib/rmhmusic/learn/machines/ear';
import * as find from '@/lib/rmhmusic/learn/machines/find-note';
import * as first from '@/lib/rmhmusic/learn/machines/first-note';
import * as flash from '@/lib/rmhmusic/learn/machines/flashcards';
import * as choice from '@/lib/rmhmusic/learn/machines/input-choice';
import * as holds from '@/lib/rmhmusic/learn/machines/key-holds';
import * as keys from '@/lib/rmhmusic/learn/machines/key-signature';
import { keyId } from '@/lib/rmhmusic/learn/theory/key-signatures';
import * as data from '@/lib/rmhmusic/learn/machines/learn-data';
import * as match from '@/lib/rmhmusic/learn/machines/match-note';
import * as chord from '@/lib/rmhmusic/learn/machines/play-chord';
import * as scale from '@/lib/rmhmusic/learn/machines/play-scale';
import * as rhythm from '@/lib/rmhmusic/learn/machines/rhythm';
import * as reading from '@/lib/rmhmusic/learn/machines/rhythm-reading';
import * as chords from '@/lib/rmhmusic/learn/machines/staff-chords';
import * as tap from '@/lib/rmhmusic/learn/machines/tap-beat';

/** mulberry32. */
function dice(seed: number) {
  let a = seed | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type Rand = () => number;
/* eslint-disable @typescript-eslint/no-explicit-any -- the machines' states and events are played blind */
type Step = (s: any, e: any) => { state: any; effects: any[] };

const int = (r: Rand, n: number) => Math.floor(r() * n);
const pick = <T>(r: Rand, xs: readonly T[]) => xs[int(r, xs.length)] as T;

const lines: string[] = [];

/** Plays `count` events and records each with the state and the effects after it. */
function play(
  m: string,
  seed: number,
  setup: object,
  initial: any,
  step: Step,
  event: (s: any, r: Rand) => object,
  r: Rand,
  count = 80,
  view: (s: any) => unknown = (s) => s,
) {
  let state = initial;
  const steps: unknown[] = [];
  for (let i = 0; i < count; i++) {
    const e = event(state, r);
    const next = step(state, e);
    state = next.state;
    steps.push([e, view(state), next.effects]);
  }
  lines.push(JSON.stringify({ m, seed, setup, start: view(initial), steps }));
}

const OUTCOMES = ['saved', 'failed', 'unauthorized', 'invalid'] as const;

/** The events every session takes, `answer` supplied by the activity. */
const session = (answer: (s: any, r: Rand) => unknown) => (s: any, r: Rand) => {
  const n = int(r, 10);
  if (s.kind === 'saving' && n < 6)
    return { type: 'answered', attempt: r() < 0.15 ? s.attempt + 1 : s.attempt, outcome: pick(r, OUTCOMES) };
  if (s.kind === 'failed' && n < 6) return { type: 'retry' };
  if (s.kind === 'asking' && n < 8) return { type: 'answer', answer: answer(s, r) };
  if (s.kind === 'feedback' && n < 8) return { type: 'next' };
  if (n === 8) return { type: pick(r, ['next', 'retry']) };
  return s.cards ? { type: 'answer', answer: answer(s, r) } : { type: 'retry' };
};

/** A session's state with its cards said briefly. */
const brief = (card: (c: any) => unknown) => (s: any) => (s.cards ? { ...s, cards: s.cards.map(card) } : s);

const runs = Number(process.argv[2] ?? 6);
for (let seed = 1; seed <= runs; seed++) {
  const r = dice(seed);
  const learning = seed % 2 === 0;

  // Find the note.
  {
    const mode = pick(r, ['keyboard-map', 'fretboard', 'grand-staff-find'] as const);
    const guitar = r() < 0.5;
    const pool = find.findNotePool(mode, guitar ? 'guitar' : 'piano');
    const targets = find.dealTargets(pool, 10, dice(seed));
    const step = learning ? find.learningStep : find.step;
    play(
      'find',
      seed,
      { mode, guitar, learning },
      find.initial(targets),
      step,
      session((s, r) => {
        const midi = r() < 0.7 ? s.cards[s.index].midi : 40 + int(r, 30);
        if (r() < 0.3) return { kind: 'position', string: int(r, 7), fret: int(r, 7) };
        return r() < 0.3 ? { kind: 'midi', midi, tapped: true } : { kind: 'midi', midi };
      }),
      r,
    );
  }
  // Flashcards.
  {
    const ids = Object.keys(DECKS);
    const deck = ids[(seed - 1) % ids.length] as string;
    const cards = buildSession(DECKS[deck]!, 10, dice(seed));
    play(
      'flash',
      seed,
      { deck, learning },
      flash.initial(cards),
      flash.stepFor(learning) as Step,
      session((s, r) => {
        const c = s.cards[s.index];
        const n = int(r, 3);
        if (n === 0) return { kind: 'midi', midi: r() < 0.6 ? c.midi : c.midi + 1 };
        if (n === 1) return { kind: 'pitch-class', pc: r() < 0.6 ? c.midi % 12 : int(r, 12) };
        const letter = r() < 0.6 ? 'CCDDEFFGGAAB'[c.midi % 12] : pick(r, [...'ABCDEFG']);
        return r() < 0.5 ? { kind: 'letter', letter } : { kind: 'letter', letter, accidental: int(r, 3) - 1 };
      }),
      r,
      80,
      brief((c) => c.id),
    );
  }
  // Play a chord.
  {
    const id = pick(r, ['chord-play-c-major', 'chords-play-major-minor', 'chords-play-dim-aug']);
    const qs = chord.playChordQuestions(id, dice(seed));
    play(
      'chord',
      seed,
      { id },
      chord.initial(qs),
      chord.step,
      session((s, r) => {
        const q = s.cards[s.index];
        const third = q.quality === 'major' || q.quality === 'augmented' ? 4 : 3;
        const fifth = q.quality === 'diminished' ? 6 : q.quality === 'augmented' ? 8 : 7;
        const all = [q.root, q.root + third, q.root + fifth];
        return { midis: r() < 0.5 ? all : r() < 0.5 ? all.slice(0, 2) : [q.root, q.root + 2, q.root + 9] };
      }),
      r,
      80,
      brief((q) => [q.root, q.quality]),
    );
  }
  // Play a scale.
  {
    const id = pick(r, ['scales-major-white', 'scales-major-all', 'scales-minor-natural']);
    const guitar = r() < 0.5;
    const qs = scale.playScaleQuestions(id, guitar ? 'guitar' : 'piano');
    const steps = { major: [0, 2, 4, 5, 7, 9, 11, 12], 'natural-minor': [0, 2, 3, 5, 7, 8, 10, 12] } as any;
    play(
      'scale',
      seed,
      { id, guitar },
      { kind: 'asking', cards: qs, index: 0, correct: 0 },
      scale.step,
      session((s, r) => {
        const q = s.cards[s.index];
        const midis = steps[q.kind].map((n: number) => q.start + n);
        if (r() < 0.2) midis[int(r, 8)] += pick(r, [-12, -1, 1, 12]);
        return { midis: r() < 0.15 ? midis.slice(0, int(r, 8)) : midis };
      }),
      r,
      80,
      brief((q) => q.start),
    );
  }
  // Key signatures.
  {
    const id = r() < 0.5 ? 'key-signatures-minor' : 'key-signatures-major';
    const qs = keys.keySignatureQuestions(id, dice(seed));
    const idOf = (k: any) => `${k.tonic.letter}${k.tonic.accidental}:${k.mode}`;
    play(
      'keys',
      seed,
      { id },
      { kind: 'asking', cards: qs, index: 0, correct: 0 },
      keys.step,
      session((s, r) => ({ id: keyId(r() < 0.7 ? s.cards[s.index].key : pick(r, s.cards[s.index].choices)) })),
      r,
      80,
      brief((q) => [idOf(q.key), q.clef, q.choices.map(idOf)]),
    );
  }
  // Read chords.
  {
    const id = r() < 0.5 ? 'chords-read-inversions' : 'chords-read-root-position';
    const bass = r() < 0.5;
    const lesson = chords.staffChordsLesson(id)!;
    const qs = chords.staffChordQuestions(id, { bass }, dice(seed));
    play(
      'read-chords',
      seed,
      { id, bass },
      chords.initial(qs),
      chords.createStaffChordsMachine(qs, lesson).step,
      session((s, r) => {
        const q = s.cards[s.index];
        const said = {
          letter: q.root.letter,
          accidental: q.root.accidental,
          quality: r() < 0.7 ? q.quality : 'minor',
        };
        return r() < 0.7 ? { ...said, inversion: r() < 0.7 ? q.inversion : int(r, 3) } : said;
      }),
      r,
      80,
      brief((q) => [q.clef, q.quality, q.inversion, q.midis, q.notes.map((n: any) => [n.written, n.accidental])]),
    );
  }
  // Ear training.
  {
    const kind = r() < 0.5 ? 'interval' : 'chord';
    const pool = (kind === 'chord' ? ['major', 'minor', 'diminished'] : ['second', 'third', 'fifth']) as any;
    const qs = ear.dealQuestions(kind, pool, 10, dice(seed));
    const base = session((s, r) => ({ name: r() < 0.7 ? s.cards[s.index].answer : pick(r, pool) }));
    play(
      'ear',
      seed,
      { kind, pool, learning },
      ear.initial(qs),
      learning ? ear.learningStep : ear.step,
      (s, r) => {
        const n = int(r, 10);
        if (n === 0) return { type: 'replay' };
        if (n < 3 && s.kind === 'asking') return { type: 'played', index: r() < 0.9 ? s.index : s.index + 1 };
        return base(s, r);
      },
      r,
      120,
    );
  }
  // Note values.
  {
    const qs = rhythm.dealValues(dice(seed));
    const m = rhythm.createValueMachine(qs, learning);
    play(
      'values',
      seed,
      { learning },
      m.initial,
      m.step,
      session((s, r) => ({ beats: r() < 0.6 ? rhythm.BEATS_OF[s.cards[s.index].value as rhythm.NoteValue] : 1 })),
      r,
    );
  }
  // 4/4 or 3/4.
  {
    const qs = rhythm.dealMeters(5, dice(seed));
    const m = rhythm.createMeterMachine(qs, learning);
    const base = session((s, r) => ({ beatsPerBar: r() < 0.6 ? s.cards[s.index].beatsPerBar : 3 }));
    play(
      'meter',
      seed,
      { learning },
      m.initial,
      m.step,
      (s, r) => {
        const n = int(r, 10);
        if (n === 0) return { type: 'replay' };
        if (n < 3 && s.kind === 'asking') return { type: 'played', index: s.index };
        return base(s, r);
      },
      r,
    );
  }
  // Pitch match and interval singing.
  {
    const sing = r() < 0.5;
    const cards = sing
      ? match.singIntervalTargets(['second', 'third', 'fifth'], 'tenor', 10, dice(seed))
      : match.matchNotePool('match-white-keys').map((midi) => ({ midi }));
    let time = 1000;
    play(
      'match',
      seed,
      { sing },
      match.initial(cards),
      match.step,
      (s, r) => {
        const n = int(r, 12);
        if (s.kind === 'saving' && n < 8) return { type: 'answered', attempt: s.attempt, outcome: pick(r, OUTCOMES) };
        if (s.kind === 'failed' && n < 8) return { type: 'retry' };
        if (s.kind === 'feedback' && n < 7) return { type: 'next' };
        if (n === 0) return { type: 'hear' };
        if (n === 1) return { type: 'hear-answer' };
        time += pick(r, [20, 150, 400]);
        const midi = s.cards && r() < 0.6 ? s.cards[s.index].midi : 55 + int(r, 20);
        const answer = { type: r() < 0.9 ? 'on' : 'off', midi, time };
        return { type: 'answer', answer: r() < 0.4 ? { ...answer, cents: int(r, 121) - 60 } : answer };
      },
      r,
      140,
    );
  }
  // Tap the beat.
  {
    const latency = pick(r, [0, -30, 120, 900]);
    const m = tap.createTapBeatMachine(latency);
    const beats = Array.from({ length: 16 }, (_, i) => 4000 + i * 750);
    play(
      'tap',
      seed,
      { latency },
      m.initial,
      m.step,
      (s, r) => {
        const token = r() < 0.9 ? (s.token ?? 0) : (s.token ?? 0) + 1;
        const n = int(r, 40);
        if (s.kind === 'ready' || s.kind === 'no-audio') return { type: n < 36 ? 'start' : 'retry' };
        if (s.kind === 'preparing' && n < 36) return { type: 'prepared', token, ok: r() < 0.85 };
        if (s.kind === 'saving') return { type: 'answered', attempt: s.attempt, outcome: pick(r, OUTCOMES) };
        if (s.kind === 'failed') return { type: 'retry' };
        if (n === 0) return { type: 'lost', token };
        if (n === 1) return { type: 'start' };
        if (s.kind === 'counting-in') return { type: 'beat', token, beat: s.beat + int(r, 3) };
        if (n < 6) return { type: 'finished', token, beats: n === 5 ? beats.slice(1) : beats };
        if (n < 20) return { type: 'beat', token, beat: (s.beat ?? 0) + 4 + int(r, 3) };
        return { type: 'tap', time: pick(r, beats) + int(r, 500) - 250 };
      },
      r,
      150,
    );
  }
  // Read rhythms.
  {
    const id = pick(r, ['rhythm-read-quarters-halves', 'rhythm-read-eighths', 'rhythm-read-ties-34']);
    const patterns = rhythmReadingPatterns(id)!;
    const latency = pick(r, [0, 80]);
    const m = reading.createRhythmReadingMachine(patterns, latency, learning);
    let taps = 0;
    play(
      'reading',
      seed,
      { id, latency, learning },
      m.initial,
      m.step,
      (s, r) => {
        const token = r() < 0.93 ? s.token : s.token + 1;
        const n = int(r, 20);
        if (s.kind === 'asking') return n < 8 ? { type: 'listen' } : n < 19 ? { type: 'begin' } : { type: 'next' };
        if (s.kind === 'listening' && n < 19) return { type: 'played', token, ok: n < 17 };
        if (s.kind === 'preparing' && n < 19) return { type: 'prepared', token, ok: n < 17 };
        if (s.kind === 'feedback') return { type: 'next' };
        if (s.kind === 'saving') return { type: 'answered', attempt: s.attempt, outcome: pick(r, OUTCOMES) };
        if (s.kind === 'failed') return { type: 'retry' };
        if (n === 0) return { type: 'lost', token };
        if (s.kind === 'counting-in') return { type: 'beat', token, beat: s.beat + int(r, 3) };
        if (n < 5) return { type: 'finished', token, barStart: 5000 };
        if (n < 8) return { type: 'beat', token, beat: (s.beat ?? 0) + 4 + int(r, 2) };
        taps += 1;
        return { type: 'tap', time: 5000 + (taps % 8) * 417 + int(r, 300) - 100 };
      },
      r,
      200,
    );
  }
  // The first note.
  play(
    'first',
    seed,
    {},
    first.initial,
    first.step,
    (s, r) =>
      r() < 0.4
        ? { type: 'note', midi: 40 + int(r, 40) }
        : r() < 0.3
          ? { type: 'retry' }
          : { type: 'answered', attempt: r() < 0.8 ? (s.attempt ?? 1) : 9, outcome: pick(r, OUTCOMES) },
    r,
    30,
  );
  // The timing check.
  play(
    'calibration',
    seed,
    {},
    calibration.initial,
    calibration.step,
    (s, r) => {
      const token = r() < 0.9 ? (s.token ?? s.seq) : s.seq + 1;
      const n = int(r, 30);
      const clicks = [1000, 1600, 2200, 2800, 3400, 4000, 4600, 5200];
      if (n === 0) return { type: pick(r, ['skip', 'dispose']) };
      if (s.kind === 'intro' || s.kind === 'done' || s.kind === 'retry') return { type: 'start' };
      if (s.kind === 'preparing')
        return n < 12 ? { type: 'prepared', token, ok: n < 11 } : { type: 'scheduled', token, clicks };
      if (s.kind === 'no-audio') return { type: 'skip' };
      if (n < 4) return { type: 'finished', token };
      if (n < 10) return { type: 'beat', token, i: int(r, 8) };
      return { type: 'tap', time: pick(r, clicks) + int(r, 1100) - 300 };
    },
    r,
    150,
  );
  // A device's life.
  {
    const errors = (e: any) => (e === null || e === undefined ? null : e.message);
    const view = (s: any) => ('error' in s ? { ...s, error: errors(s.error) } : s);
    let state: lifecycle.State = lifecycle.initial;
    const steps: unknown[] = [];
    for (let i = 0; i < 80; i++) {
      const run = 'run' in state ? (r() < 0.8 ? state.run : state.run + 1) : 1;
      const n = int(r, 4);
      const e =
        n === 0 ? { type: 'start' } : n === 1 ? { type: 'stop' } : { type: n === 2 ? 'started' : 'failed', run };
      const out = lifecycle.step(state, e.type === 'failed' ? ({ ...e, error: new Error('no') } as any) : (e as any));
      state = out.state;
      steps.push([
        e.type === 'failed' ? { ...e, error: 'no' } : e,
        view(state),
        out.effects.map((f: any) => ('error' in f ? { ...f, error: errors(f.error) } : f)),
      ]);
    }
    lines.push(JSON.stringify({ m: 'device', seed, setup: {}, start: view(lifecycle.initial), steps }));
  }
  // Choosing an input.
  play(
    'choice',
    seed,
    {},
    choice.initial,
    choice.step,
    (s, r) =>
      r() < 0.5
        ? { type: 'choose', input: pick(r, ['screen', 'keys', 'midi', 'mic']) }
        : { type: 'settled', token: r() < 0.8 ? s.seq : s.seq + 1, ok: r() < 0.5 },
    r,
    40,
  );
  // Who holds which key.
  play(
    'holds',
    seed,
    {},
    holds.initial,
    holds.step,
    (_, r) => {
      const midi = 60 + int(r, 3);
      const pointer = int(r, 3);
      const key = pick(r, [' ', 'Enter', 'a']);
      return pick(r, [
        { type: 'pointer-down', pointer, midi, primary: r() < 0.9 },
        { type: 'pointer-enter', pointer, midi, pressed: r() < 0.7 },
        { type: 'pointer-off', pointer, midi },
        { type: 'pointer-lift', pointer },
        { type: 'pointer-exit', pointer },
        { type: 'key-down', midi, key, repeat: r() < 0.3 },
        { type: 'key-up', midi, key },
        { type: 'blur', midi },
        ...(r() < 0.2 ? [{ type: 'release-all' }] : []),
      ]);
    },
    r,
    150,
  );
  // Completions, shown at once and settled.
  {
    let state = data.step(data.initial, { type: 'load' }).state;
    state = data.step(state, { type: 'loaded', token: 1, profile: {} as any, progress: [] }).state;
    const rows: unknown[] = [];
    for (let i = 0; i < 30; i++) {
      const done = {
        lessonId: pick(r, ['rhythm-note-values', 'rhythm-44-vs-34', 'rhythm-tap-the-beat']),
        stars: int(r, 6) - 1 + pick(r, [0, 0.4, 0.5]),
        score: int(r, 130) - 10 + pick(r, [0, 0.5]),
        at: `2026-01-01T00:00:${String(i).padStart(2, '0')}.000Z`,
      };
      const out = data.step(state, { type: 'complete', ...done });
      state = out.state;
      const post = out.effects.find((f) => f.type === 'post') as any;
      rows.push([done, post.body, data.viewProgress(state)]);
    }
    lines.push(JSON.stringify({ m: 'complete', seed, setup: {}, rows }));
  }
}

writeFileSync(join(import.meta.dirname, '../tests/data/machines.jsonl'), `${lines.join('\n')}\n`);
console.log(`${lines.length} runs`);
