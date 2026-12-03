/**
 * The score editor's rules — a pure reducer, client-safe. `components/rmhmusic/score/useScoreEditor.ts`
 * wraps it in React; everything that decides what an edit does lives here, so it is tested without a DOM.
 *
 * - **Cursor:** `(measure, event)`. An `event` below the measure's length selects that event; an `event`
 *   equal to the length is the insertion point at the end of the measure. Entering a note inserts at the
 *   cursor and moves on; filling a measure at its end moves to the next (making one when there is none).
 * - **Meter:** an edit never refuses a measure for adding up wrong (a half-written bar is normal while
 *   writing); `measureStatus` flags it for the screen instead.
 * - **Undo:** every edit that changes the score pushes the previous score and cursor (100 deep); an
 *   edit clears redo. Moving the cursor or the input choices is not an edit.
 * - **Tab:** a fret on a string sets the pitch from the tuning and capo, so staff and tab never disagree.
 *   A string or fret out of range is refused and leaves everything as it was.
 * - **Never invalid:** every result is checked against `scoreDocSchema`; one that fails (a cap reached) is
 *   refused as a whole.
 */
import { eventBeats, headMidi } from './melody';
import {
  MAX_EVENTS_PER_MEASURE,
  MAX_HEADS,
  MAX_MEASURES,
  scoreDocSchema,
  type Duration,
  type NoteHead,
  type ScoreDoc,
  type ScoreEvent,
} from './schema';

export type Pitch = NoteHead['pitch'];
export interface Cursor {
  measure: number;
  event: number;
}
interface Snapshot {
  doc: ScoreDoc;
  cursor: Cursor;
}

export interface EditorState {
  doc: ScoreDoc;
  /** The score as last saved: `doc !== saved` is "unsaved changes". */
  saved: ScoreDoc;
  cursor: Cursor;
  /** What the next note or rest is made of. */
  duration: Duration;
  dots: 0 | 1 | 2;
  /** Applied to the next lettered note, then cleared. */
  accidental: -1 | 0 | 1;
  /** The octave a lettered note lands in. */
  octave: number;
  past: Snapshot[];
  future: Snapshot[];
}

export type EditorAction =
  | { type: 'insertNote'; letter: Pitch['letter'] }
  | { type: 'insertPitch'; pitch: Pitch }
  | { type: 'addHead'; pitch: Pitch }
  | { type: 'insertRest' }
  | { type: 'setDuration'; dur: Duration }
  | { type: 'toggleDot' }
  | { type: 'setAccidental'; alter: -1 | 0 | 1 }
  | { type: 'shiftOctave'; by: number }
  | { type: 'shiftPitch'; semitones: number }
  | { type: 'toggleTie' }
  | { type: 'setFret'; string: number; fret: number }
  | { type: 'addChord'; symbol: string }
  | { type: 'deleteEvent' }
  | { type: 'moveCursor'; delta: number }
  | { type: 'moveCursorTo'; measure: number; event: number }
  | { type: 'addMeasure' }
  | { type: 'deleteMeasure' }
  | { type: 'setMeta'; patch: Partial<ScoreDoc['meta']> }
  /** The score that reached the server (default: the current one). */
  | { type: 'markSaved'; doc?: ScoreDoc }
  | { type: 'undo' }
  | { type: 'redo' };

const HISTORY_DEPTH = 100;
const LETTERS = ['C', 'D', 'E', 'F', 'G', 'A', 'B'] as const;
const NATURAL_PC = [0, 2, 4, 5, 7, 9, 11];
const SHARP_SPELLING: [number, -1 | 0 | 1][] = [
  [0, 0],
  [0, 1],
  [1, 0],
  [1, 1],
  [2, 0],
  [3, 0],
  [3, 1],
  [4, 0],
  [4, 1],
  [5, 0],
  [5, 1],
  [6, 0],
];
const FLAT_SPELLING: [number, -1 | 0 | 1][] = [
  [0, 0],
  [1, -1],
  [1, 0],
  [2, -1],
  [2, 0],
  [3, 0],
  [4, -1],
  [4, 0],
  [5, -1],
  [5, 0],
  [6, -1],
  [6, 0],
];
const DURATIONS: Duration[] = ['w', 'h', 'q', '8', '16', '32', '64'];

/** The pitch of a MIDI note, spelled with sharps, or flats in a flat key. */
export function spellMidi(midi: number, fifths: number): Pitch {
  const pc = ((midi % 12) + 12) % 12;
  const [li, alter] = (fifths < 0 ? FLAT_SPELLING : SHARP_SPELLING)[pc]!;
  let octave = Math.floor(midi / 12) - 1;
  // B♯ and C♭ would change octave; neither is in the tables, but keep the sum honest.
  if (NATURAL_PC[li]! + alter < 0) octave += 1;
  return { letter: LETTERS[li]!, alter, octave: Math.max(0, Math.min(8, octave)) };
}

/** Quarter-note beats a measure holds: the meter, or the pickup for the first measure. */
export function measureCapacity(doc: ScoreDoc, index: number): number {
  if (index === 0 && doc.meta.pickup > 0) return doc.meta.pickup;
  return (doc.meta.beats * 4) / doc.meta.beatType;
}

export type MeasureStatus = 'ok' | 'short' | 'over';

export function measureStatus(doc: ScoreDoc, index: number): MeasureStatus {
  const events = doc.measures[index]?.events ?? [];
  const used = events.reduce((sum, e) => sum + eventBeats(e), 0);
  const cap = measureCapacity(doc, index);
  if (Math.abs(used - cap) < 1e-6) return 'ok';
  return used < cap ? 'short' : 'over';
}

/** The measures that do not add up to the meter, ignoring an empty last measure (the next one to write). */
export function flaggedMeasures(doc: ScoreDoc): number[] {
  const out: number[] = [];
  doc.measures.forEach((m, i) => {
    if (m.events.length === 0 && i === doc.measures.length - 1) return;
    if (measureStatus(doc, i) !== 'ok') out.push(i);
  });
  return out;
}

export function initialState(doc: ScoreDoc): EditorState {
  return {
    doc,
    saved: doc,
    cursor: { measure: 0, event: 0 },
    duration: 'q',
    dots: 0,
    accidental: 0,
    octave: doc.meta.clef === 'bass' ? 3 : 4,
    past: [],
    future: [],
  };
}

const eventsAt = (doc: ScoreDoc, m: number): readonly ScoreEvent[] => doc.measures[m]?.events ?? [];

function commit(state: EditorState, doc: ScoreDoc, cursor: Cursor, extra: Partial<EditorState> = {}): EditorState {
  if (!scoreDocSchema.safeParse(doc).success) return state;
  return {
    ...state,
    ...extra,
    doc,
    cursor,
    past: [...state.past, { doc: state.doc, cursor: state.cursor }].slice(-HISTORY_DEPTH),
    future: [],
  };
}

function withEvents(doc: ScoreDoc, m: number, events: ScoreEvent[]): ScoreDoc {
  return { ...doc, measures: doc.measures.map((x, i) => (i === m ? { events } : x)) };
}

/** The cursor after the measure `m` has been filled at its end: the next measure's start, made if needed. */
function advance(doc: ScoreDoc, m: number, e: number): { doc: ScoreDoc; cursor: Cursor } {
  const events = eventsAt(doc, m);
  const full = e === events.length && events.reduce((s, x) => s + eventBeats(x), 0) >= measureCapacity(doc, m) - 1e-6;
  if (!full) return { doc, cursor: { measure: m, event: e } };
  if (m + 1 < doc.measures.length) return { doc, cursor: { measure: m + 1, event: 0 } };
  if (doc.measures.length >= MAX_MEASURES) return { doc, cursor: { measure: m, event: e } };
  return { doc: { ...doc, measures: [...doc.measures, { events: [] }] }, cursor: { measure: m + 1, event: 0 } };
}

function insertEvent(state: EditorState, ev: ScoreEvent): EditorState {
  const { measure: m, event: e } = state.cursor;
  const events = [...eventsAt(state.doc, m)];
  if (events.length >= MAX_EVENTS_PER_MEASURE) return state;
  events.splice(e, 0, ev);
  const next = advance(withEvents(state.doc, m, events), m, e + 1);
  return commit(state, next.doc, next.cursor, { accidental: 0 });
}

const selected = (state: EditorState): ScoreEvent | undefined =>
  eventsAt(state.doc, state.cursor.measure)[state.cursor.event];

function replaceSelected(state: EditorState, fn: (e: ScoreEvent) => ScoreEvent): EditorState {
  const ev = selected(state);
  if (!ev) return state;
  const { measure: m, event: e } = state.cursor;
  const events = eventsAt(state.doc, m).map((x, i) => (i === e ? fn(x) : x));
  return commit(state, withEvents(state.doc, m, events), state.cursor);
}

const newNote = (state: EditorState, heads: NoteHead[]): ScoreEvent => ({
  kind: 'note',
  heads,
  dur: state.duration,
  dots: state.dots,
});

/** Where the cursor goes by `delta` steps: every event, then each measure's end slot. */
function stepped(doc: ScoreDoc, c: Cursor, delta: number): Cursor {
  let { measure, event } = c;
  for (let n = Math.abs(delta); n > 0; n--) {
    if (delta > 0) {
      if (event < eventsAt(doc, measure).length) event++;
      else if (measure + 1 < doc.measures.length) {
        measure++;
        event = 0;
      }
    } else if (event > 0) event--;
    else if (measure > 0) {
      measure--;
      event = eventsAt(doc, measure).length;
    }
  }
  return { measure, event };
}

function stripOutOfRangeTabs(doc: ScoreDoc): ScoreDoc {
  const strings = doc.meta.tuning.length;
  return {
    ...doc,
    measures: doc.measures.map((m) => ({
      events: m.events.map((e) =>
        e.kind === 'note'
          ? {
              ...e,
              heads: e.heads.map(({ tab, ...h }) => (tab && tab.string > strings ? h : tab ? { ...h, tab } : h)),
            }
          : e,
      ),
    })),
  };
}

export function reduce(state: EditorState, a: EditorAction): EditorState {
  const { doc } = state;
  switch (a.type) {
    case 'insertNote':
      return insertEvent(
        state,
        newNote(state, [{ pitch: { letter: a.letter, alter: state.accidental, octave: state.octave } }]),
      );
    case 'insertPitch':
      return insertEvent(state, newNote(state, [{ pitch: a.pitch }]));
    case 'addHead': {
      const ev = selected(state);
      if (!ev || ev.kind !== 'note' || ev.heads.length >= MAX_HEADS) return state;
      const midi = 12 * (a.pitch.octave + 1) + NATURAL_PC[LETTERS.indexOf(a.pitch.letter)]! + a.pitch.alter;
      if (ev.heads.some((h) => headMidi(h) === midi)) return state;
      return replaceSelected(state, (x) => (x.kind === 'note' ? { ...x, heads: [...x.heads, { pitch: a.pitch }] } : x));
    }
    case 'insertRest':
      return insertEvent(state, { kind: 'rest', dur: state.duration, dots: state.dots });
    case 'setDuration': {
      const next = { ...state, duration: a.dur };
      return selected(state) ? replaceSelected(next, (e) => ({ ...e, dur: a.dur })) : next;
    }
    case 'toggleDot': {
      const dots = ((state.dots + 1) % 3) as 0 | 1 | 2;
      const next = { ...state, dots };
      return selected(state) ? replaceSelected(next, (e) => ({ ...e, dots })) : next;
    }
    case 'setAccidental':
      return { ...state, accidental: state.accidental === a.alter ? 0 : a.alter };
    case 'shiftOctave': {
      if (selected(state)) return state;
      return { ...state, octave: Math.max(0, Math.min(8, state.octave + a.by)) };
    }
    case 'shiftPitch':
      return replaceSelected(state, (e) =>
        e.kind === 'note'
          ? {
              ...e,
              heads: e.heads.map((h) => ({
                pitch: spellMidi(headMidi(h) + a.semitones, doc.meta.fifths),
                ...(h.tieNext ? { tieNext: true } : {}),
              })),
            }
          : e,
      );
    case 'toggleTie':
      return replaceSelected(state, (e) => {
        if (e.kind !== 'note') return e;
        const on = !e.heads.every((h) => h.tieNext);
        return {
          ...e,
          heads: e.heads.map(({ tieNext: _t, ...h }) => (on ? { ...h, tieNext: true } : h)),
        };
      });
    case 'setFret': {
      const strings = doc.meta.tuning.length;
      if (!Number.isInteger(a.string) || a.string < 1 || a.string > strings) return state;
      if (!Number.isInteger(a.fret) || a.fret < 0 || a.fret > 30) return state;
      const open = doc.meta.tuning[strings - a.string]!;
      const pitch = spellMidi(open + doc.meta.capo + a.fret, doc.meta.fifths);
      const head: NoteHead = { pitch, tab: { string: a.string, fret: a.fret } };
      const ev = selected(state);
      if (ev?.kind === 'note') {
        // A fret on the selected note replaces the head on that string, or adds a head for a chord.
        return replaceSelected(state, (x) => {
          if (x.kind !== 'note') return x;
          const same = x.heads.findIndex((h) => h.tab?.string === a.string);
          if (same >= 0)
            return {
              ...x,
              heads: x.heads.map((h, i) => (i === same ? { ...head, ...(h.tieNext ? { tieNext: true } : {}) } : h)),
            };
          if (x.heads.length >= MAX_HEADS) return x;
          return { ...x, heads: [...x.heads, head] };
        });
      }
      return insertEvent(state, newNote(state, [head]));
    }
    case 'addChord': {
      const symbol = a.symbol.trim().slice(0, 16);
      return replaceSelected(state, (e) => {
        if (e.kind !== 'note') return e;
        const { chord: _old, ...rest } = e;
        return symbol ? { ...rest, chord: symbol } : rest;
      });
    }
    case 'deleteEvent': {
      const { measure: m, event: e } = state.cursor;
      // At the end of a measure, Backspace removes the event before the cursor.
      const at = selected(state) ? e : e - 1;
      if (at < 0) return state;
      const events = eventsAt(doc, m).filter((_, i) => i !== at);
      return commit(state, withEvents(doc, m, events), { measure: m, event: at });
    }
    case 'moveCursor':
      return { ...state, cursor: stepped(doc, state.cursor, a.delta) };
    case 'moveCursorTo': {
      const m = Math.max(0, Math.min(doc.measures.length - 1, a.measure));
      return { ...state, cursor: { measure: m, event: Math.max(0, Math.min(eventsAt(doc, m).length, a.event)) } };
    }
    case 'addMeasure': {
      if (doc.measures.length >= MAX_MEASURES) return state;
      const at = state.cursor.measure + 1;
      const measures = [...doc.measures.slice(0, at), { events: [] }, ...doc.measures.slice(at)];
      return commit(state, { ...doc, measures }, { measure: at, event: 0 });
    }
    case 'deleteMeasure': {
      if (doc.measures.length <= 1) return state;
      const m = state.cursor.measure;
      const measures = doc.measures.filter((_, i) => i !== m);
      return commit(state, { ...doc, measures }, { measure: Math.min(m, measures.length - 1), event: 0 });
    }
    case 'setMeta': {
      const next = stripOutOfRangeTabs({ ...doc, meta: { ...doc.meta, ...a.patch } });
      return commit(state, next, state.cursor);
    }
    case 'markSaved':
      return { ...state, saved: a.doc ?? state.doc };
    case 'undo': {
      const prev = state.past.at(-1);
      if (!prev) return state;
      return {
        ...state,
        doc: prev.doc,
        cursor: prev.cursor,
        past: state.past.slice(0, -1),
        future: [{ doc: state.doc, cursor: state.cursor }, ...state.future],
      };
    }
    case 'redo': {
      const next = state.future[0];
      if (!next) return state;
      return {
        ...state,
        doc: next.doc,
        cursor: next.cursor,
        past: [...state.past, { doc: state.doc, cursor: state.cursor }],
        future: state.future.slice(1),
      };
    }
  }
}

export const DURATION_KEYS: Record<string, Duration> = {
  '1': '64',
  '2': '32',
  '3': '16',
  '4': '8',
  '5': 'q',
  '6': 'h',
  '7': 'w',
};
export const DURATION_ORDER = DURATIONS;
