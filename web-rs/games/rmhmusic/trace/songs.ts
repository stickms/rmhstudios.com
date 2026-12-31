/**
 * What the TypeScript songs, scores and songbook rules do with made-up songs and scores, for `tests/songs.rs`:
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/rmhmusic/trace/songs.ts [seeds]
 *
 * `SONGS_TRACE=<file>` writes there, and tells the test to read it.
 *
 * One line a case: `[kind, input..., what came out]`.
 */
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { blankScore } from '@/lib/rmhmusic/score/blank';
import { keyToAction } from '@/lib/rmhmusic/score/editor-keys';
import {
  flaggedMeasures,
  initialState,
  reduce,
  type EditorAction,
  type EditorState,
} from '@/lib/rmhmusic/score/editor';
import { cursorRect, deriveTab, eventAt, layoutScore } from '@/lib/rmhmusic/score/layout';
import { scoreToSong } from '@/lib/rmhmusic/score/melody';
import { parseMusicXml, toMusicXml } from '@/lib/rmhmusic/score/musicxml';
import { buildTimeline, indexOfEvent, measureRange } from '@/lib/rmhmusic/score/playback';
import { createPlayer } from '@/lib/rmhmusic/score/player';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { tiePairs } from '@/lib/rmhmusic/score/ties';
import { SONGS } from '@/lib/rmhmusic/learn/songs/__fixtures__/builtin-songs';
import { takesNote } from '@/lib/rmhmusic/learn/songs/hear-gate';
import { scoreLayout } from '@/lib/rmhmusic/learn/songs/layout';
import { createSongMachine, cursorOf, marksOf, nextDue, type SongEvent } from '@/lib/rmhmusic/learn/songs/machine';
import { notesOf, phraseAt, songBeats, SONG_VERSIONS, type Song, type SongKey } from '@/lib/rmhmusic/learn/songs/score';
import { checkSongRun, type SongRunRecord } from '@/lib/rmhmusic/learn/songs/scoring';
import { segmentSong, spotBpm, spotReducer, spotSegments, type SpotState } from '@/lib/rmhmusic/learn/songs/spot';
import { songForRange, versionFor } from '@/lib/rmhmusic/learn/songs/transpose';
import { folderLines, searchText } from '@/lib/rmhmusic/songbook/library';

let state = 1;
/** mulberry32. */
function random(): number {
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const upTo = (n: number) => Math.floor(random() * n);
const pick = <T>(list: readonly T[]): T => list[upTo(list.length)]!;

const lines: string[] = [];
const out = (...line: unknown[]) => lines.push(JSON.stringify(line));

const LETTERS = ['C', 'D', 'E', 'F', 'G', 'A', 'B'] as const;
const PC = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
const KEYS: SongKey[] = ['C', 'G', 'D', 'A', 'F', 'Bb', 'Eb', 'E', 'B', 'Ab', 'F#', 'Db', 'C#', 'Gb', 'Cb'];

function madeSong(): Song {
  const beatsPerBar = pick([2, 3, 4]);
  const pickup = random() < 0.3 ? 1 : 0;
  const bars = Array.from({ length: 1 + upTo(14) }, (_, b) => {
    let left = b === 0 && pickup ? pickup : beatsPerBar;
    const bar: Song['bars'][number][number][] = [];
    while (left > 0) {
      const beats = Math.min(left, pick([0.5, 0.5, 0.5, 1, 1, 1.5, 2, 3, 4]));
      left -= beats;
      const letter = pick(LETTERS);
      const octave = 3 + upTo(3);
      const alter = random() < 0.8 ? 0 : pick([-1, 1] as const);
      bar.push({
        letter,
        alter,
        octave,
        pitch: 12 * (octave + 1) + PC[letter] + alter,
        beats,
        ...(random() < 0.05 ? { restBefore: 1 } : {}),
      });
    }
    return bar;
  });
  return { id: 'made', title: 'Made', composer: 'X', key: pick(KEYS), beatsPerBar, bpm: 40 + upTo(160), pickup, bars };
}

function madeRecord(song: Song, mode: 'wait' | 'play'): SongRunRecord {
  const n = notesOf(song).length;
  const good = random();
  if (mode === 'wait') return { mode, wrong: Array.from({ length: n }, () => (random() < good ? 0 : upTo(4))) };
  return {
    mode,
    notes: Array.from({ length: n }, () =>
      random() < good
        ? { outcome: 'right' as const, offMs: upTo(401) - 200 }
        : random() < 0.5
          ? { outcome: 'wrong' as const, offMs: upTo(401) - 200 }
          : { outcome: 'missed' as const, offMs: null },
    ),
    extras: random() < 0.7 ? 0 : upTo(n * 4 + 2),
  };
}

function songCases(song: Song) {
  out(
    'song',
    song,
    notesOf(song),
    songBeats(song),
    [0, 3, 9, 200].map((i) => phraseAt(song, i)),
  );
  for (const version of SONG_VERSIONS)
    for (const width of [pick([40, 260, 340, 620 + upTo(400)])])
      out('layout', song, version, width, scoreLayout(song, version, width));
  for (const range of ['soprano', 'alto', 'tenor', 'bass'] as const)
    out('range', song, range, songForRange(song, range));
  for (let i = 0; i < 3; i++) {
    const mode = i % 2 ? 'play' : 'wait';
    const record = madeRecord(song, mode);
    const segments = spotSegments(song, record);
    out('record', song, record, checkSongRun(song, record), segments);
    if (segments[0])
      out(
        'segment',
        song,
        segments[0],
        segmentSong(song, segments[0]),
        [50, 60, 73, 100, 140].map((p) => spotBpm(song, p)),
      );
    if (segments.length === 0) continue;
    let spot: SpotState | null = spotReducer(null, { type: 'open', segments, mode });
    const steps: unknown[] = [];
    for (let k = 0; k < 12 && spot; k++) {
      const r = random();
      const action =
        r < 0.1
          ? ({ type: 'next' } as const)
          : r < 0.2
            ? ({ type: 'toggle-loop' } as const)
            : ({ type: 'pass', record: madeRecord(segmentSong(song, segments[spot.index]!), mode) } as const);
      spot = spotReducer(spot, action);
      steps.push([action, spot]);
    }
    out('spot', segments, mode, steps);
  }
}

function machineCase(song: Song) {
  const version = pick(SONG_VERSIONS);
  const mode = pick(['wait', 'play'] as const);
  const machine = createSongMachine({ song, version, mode });
  let s = machine.initial;
  let time = 1000;
  const steps: unknown[] = [];
  for (let i = 0; i < 130; i++) {
    const r = random();
    let event: SongEvent;
    const want = s.pitches[Math.max(0, cursorOf(s))] ?? 60;
    if (s.kind === 'ready' && r < 0.8) event = { type: 'start', at: time };
    else if (s.kind === 'counting' && r < 0.85)
      event = {
        type: 'begin',
        token: random() < 0.9 ? s.token : s.token - 1,
        t0: time + 2000,
        beatMs: pick([300, 500, 1000]),
        latencyMs: pick([-10, 0, 40, 120]),
        calibrated: random() < 0.5,
      };
    else if (s.kind === 'saving' && r < 0.8)
      event = {
        type: 'answered',
        attempt: random() < 0.9 ? s.attempt : 0,
        outcome: pick(['saved', 'failed', 'unauthorized', 'invalid', 'unsaved'] as const),
      };
    else if (s.kind === 'failed' && r < 0.6) event = { type: 'retry' };
    else if (r < 0.01) event = { type: 'stop', why: pick(['away', 'dialog', 'sound'] as const) };
    else if (r < 0.015) event = { type: 'again' };
    else if (s.kind === 'waiting' && r < 0.06) event = { type: 'skip' };
    else {
      time = Math.round(time + random() * 400);
      const due = nextDue(s);
      if (due !== null && r < 0.5) {
        time = Math.max(time, Math.round(due));
        event = { type: 'tick', at: Math.max(time, due) };
      } else
        event = {
          type: 'note',
          note: {
            type: random() < 0.9 ? 'on' : 'off',
            midi: random() < 0.7 ? want + pick([0, 0, 0, 12, -12]) : 40 + upTo(40),
            time: time - (random() < 0.05 ? 5000 : 0),
            source: pick(['mic', 'midi', 'keys', 'screen'] as const),
          },
        };
    }
    const step = machine.step(s, event);
    s = step.state;
    steps.push([event, s, step.effects, cursorOf(s), marksOf(s), nextDue(s)]);
  }
  out('machine', song, version, mode, steps);
}

const CHORDS = ['C', 'G#m7', 'Bbmaj7', 'longchordsymbolxxxxx', '  ', 'Am/E', 'N.C.', '<&>'];
function madeAction(s: EditorState): EditorAction {
  const pitch = () => ({ letter: pick(LETTERS), alter: pick([-1, 0, 0, 1] as const), octave: 2 + upTo(5) });
  const r = upTo(30);
  if (r < 7) return { type: 'insertNote', letter: pick(LETTERS) };
  const rest: EditorAction[] = [
    { type: 'insertPitch', pitch: pitch() },
    { type: 'addHead', pitch: pitch() },
    { type: 'insertRest' },
    { type: 'setDuration', dur: pick(['w', 'h', 'q', 'q', '8', '8', '16', '32', '64'] as const) },
    { type: 'toggleDot' },
    { type: 'setAccidental', alter: pick([-1, 0, 1] as const) },
    { type: 'shiftOctave', by: pick([-3, -1, 1, 3]) },
    { type: 'shiftPitch', semitones: pick([-12, -1, 1, 12]) },
    { type: 'toggleTie' },
    { type: 'toggleTie' },
    { type: 'setFret', string: upTo(9), fret: upTo(33) - 1 },
    { type: 'addChord', symbol: pick(CHORDS) },
    { type: 'deleteEvent' },
    { type: 'moveCursor', delta: pick([-3, -1, 1, 3]) },
    { type: 'moveCursorTo', measure: upTo(12) - 2, event: upTo(8) - 2 },
    { type: 'addMeasure' },
    { type: 'deleteMeasure' },
    {
      type: 'setMeta',
      patch: pick<Partial<ScoreDoc['meta']>>([
        { fifths: upTo(17) - 8 },
        { beats: 1 + upTo(8) },
        { beatType: pick([2, 4, 8] as const) },
        { bpm: upTo(400) },
        { pickup: pick([0, 1, 1.5]) },
        { capo: upTo(14) },
        { tuning: [28, 33, 38, 43] },
        { clef: pick(['treble', 'treble8', 'bass'] as const) },
        { display: pick(['staff', 'tab', 'both'] as const) },
      ]),
    },
    { type: 'undo' },
    { type: 'undo' },
    { type: 'redo' },
    { type: 'markSaved' },
  ];
  return rest[upTo(rest.length)]!;
}

function scoreCase() {
  let s = initialState(blankScore(pick(['guitar', 'bass', 'piano', 'voice', 'ukulele', 'other'] as const)));
  const steps: unknown[] = [];
  for (let i = 0; i < 100; i++) {
    const action = madeAction(s);
    const next = reduce(s, action);
    const changed = next !== s;
    s = next;
    steps.push([
      action,
      changed,
      i % 20 === 19 ? s.doc : null,
      s.cursor,
      [s.duration, s.dots, s.accidental, s.octave, s.past.length, s.future.length],
      s.doc === s.saved,
    ]);
  }
  out('editor', s.saved === s.doc ? s.doc : null, steps.length);
  return { steps, doc: s.doc };
}

function docCases(doc: ScoreDoc) {
  out('doc', doc, {
    flagged: flaggedMeasures(doc),
    ties: tiePairs(doc),
    song: scoreToSong(doc, { id: 'a', title: 'T', composer: 'C' }),
    timeline: buildTimeline(doc),
  });
  for (const width of [100, 375, 720, 1100]) {
    const layout = layoutScore(doc, width);
    const rects = [0, 1, 3].flatMap((measure) => [0, 1, 5].map((event) => cursorRect(layout, doc, { measure, event })));
    out('scorelayout', doc, width, layout, rects, eventAt(layout, width / 3, 30));
  }
  const xml = toMusicXml(doc, { title: 'A <"title"> & more', composer: "O'Neil" });
  out('toxml', doc, xml);
  out('xml', xml, parsed(xml));
  // And what a damaged file reads as.
  for (let i = 0; i < 3; i++) {
    const at = upTo(xml.length);
    const bad =
      i === 0
        ? xml.slice(0, at) + xml.slice(at + 1 + upTo(30))
        : i === 1
          ? xml.replace(/<type>\w+<\/type>/g, '')
          : xml.replace(/<duration>\d+<\/duration>/, '<duration>7</duration>').replace('<step>', '<step> ');
    out('xml', bad, parsed(bad));
  }
  const tl = buildTimeline(doc);
  out(
    'ranges',
    doc,
    [0, 1, 2, 9].map((m) => [measureRange(tl, m), indexOfEvent(tl, m, 0), indexOfEvent(tl, m, 2)]),
  );
  out(
    'tabs',
    doc,
    doc.measures.flatMap((m) =>
      m.events.flatMap((e) =>
        e.kind === 'note' ? e.heads.map((h) => deriveTab(h, doc.meta.tuning, doc.meta.capo, -12)) : [],
      ),
    ),
  );
}

function parsed(xml: string) {
  try {
    return parseMusicXml(xml);
  } catch (error) {
    return { error: (error as Error).message };
  }
}

/** The player against a clock of its own. */
function playerCase(doc: ScoreDoc) {
  const timeline = buildTimeline(doc);
  if (timeline.length === 0) return;
  let now = 0;
  let timers: { at: number; id: number; run: () => void }[] = [];
  let ids = 0;
  const real = [globalThis.setTimeout, globalThis.clearTimeout] as const;
  globalThis.setTimeout = ((run: () => void, ms = 0) => {
    timers.push({ at: now + ms, id: ++ids, run });
    return ids;
  }) as unknown as typeof setTimeout;
  globalThis.clearTimeout = ((id: number) => {
    timers = timers.filter((t) => t.id !== id);
  }) as unknown as typeof clearTimeout;
  const heard: unknown[] = [];
  const bpm = doc.meta.bpm;
  const player = createPlayer(
    timeline,
    { bpm, onPosition: (i) => heard.push(['at', now, i]), onEnd: () => heard.push(['end', now]) },
    {
      now: () => now,
      playNote: (midi) => {
        const from = now;
        heard.push(['on', now, midi]);
        return () => heard.push(['off', from, midi, now - from]);
      },
    },
  );
  const acts: unknown[] = [];
  const act = (name: string, ...args: unknown[]) => {
    acts.push([now, name, ...args]);
  };
  const range = measureRange(timeline, 0);
  if (random() < 0.3 && range) {
    player.setLoop(range);
    act('loop', range.from, range.to);
  }
  player.play(0);
  act('play', 0);
  for (let i = 0; i < 400; i++) {
    timers.sort((a, b) => a.at - b.at || a.id - b.id);
    const next = timers[0];
    // Never at the time of a timer: which came first could not be told from the list of acts.
    if (random() < 0.05 && (!next || next.at > now + 1e-3)) {
      now = next ? Math.min((now + next.at) / 2, now + 50) : now + 50;
      const r = random();
      if (r < 0.5) {
        const s = pick([0.5, 0.75, 1, 1.25]);
        player.setSpeed(s);
        act('speed', s);
      } else {
        const to = upTo(timeline.length);
        player.seek(to);
        act('seek', to);
      }
      continue;
    }
    if (!next) break;
    timers.shift();
    now = next.at;
    next.run();
  }
  player.dispose();
  [globalThis.setTimeout, globalThis.clearTimeout] = real;
  out(
    'player',
    doc,
    acts,
    heard.filter((h) => (h as unknown[])[0] !== 'off'),
  );
}

const seeds = Number(process.argv[2] ?? 4);
for (const song of SONGS.slice(0, 2)) songCases(song);
for (let seed = 1; seed <= seeds; seed++) {
  state = seed * 977;
  const song = madeSong();
  songCases(song);
  for (let i = 0; i < 2; i++) machineCase(i % 2 ? song : { ...song, bars: song.bars.slice(0, 2) });
  const { steps, doc } = scoreCase();
  lines.pop();
  out('editor', steps);
  docCases(doc);
  playerCase(doc);
}
for (const instrument of ['piano', 'guitar', 'voice'] as const)
  for (const range of [undefined, 'soprano', 'alto', 'tenor', 'bass'] as const)
    out('versionfor', instrument, range ?? null, versionFor(instrument, range));
for (const key of [
  'a',
  'B',
  'g',
  'h',
  '1',
  '5',
  '7',
  '8',
  'r',
  'T',
  '.',
  '#',
  '+',
  '-',
  'Backspace',
  'Delete',
  'ArrowLeft',
  'ArrowRight',
  'ArrowUp',
  'ArrowDown',
  'PageUp',
  'PageDown',
  'm',
  'z',
  'Z',
  'y',
  'Enter',
])
  for (let mods = 0; mods < 16; mods++) {
    const press = { key, shiftKey: !!(mods & 1), ctrlKey: !!(mods & 2), metaKey: !!(mods & 4), altKey: !!(mods & 8) };
    out('key', press, keyToAction(press));
  }
for (let i = 0; i < 60; i++) {
  const t = 1000 + upTo(2000);
  const hearing = { startedAt: 1500, endsAt: 2000, cancelledAt: random() < 0.5 ? null : 1500 + upTo(900) };
  const source = pick(['mic', 'midi', 'keys', 'screen'] as const);
  out('gate', hearing, t, source, takesNote(hearing, { time: t, source }));
}
for (let i = 0; i < 20; i++) {
  const n = upTo(9);
  const folders = Array.from({ length: n }, (_, k) => ({
    id: `f${k}`,
    name: pick(['Alpha', 'beta', 'Gamma', 'delta', 'Zed', 'ant']) + upTo(10),
    parentId: random() < 0.5 ? null : `f${upTo(n + 1)}`,
    songCount: upTo(5),
  }));
  out(
    'folders',
    folders,
    folderLines(folders).map((f) => [f.id, f.depth]),
  );
}
for (const raw of ['', '   ', ' a ', 'x'.repeat(100), '\t ode ']) out('search', raw, searchText(raw) ?? null);

writeFileSync(
  process.env.SONGS_TRACE ?? join(import.meta.dirname, '../tests/data/songs.jsonl'),
  `${lines.join('\n')}\n`,
);
