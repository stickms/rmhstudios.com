import { describe, expect, it } from 'vitest';
import { blankScore } from '../blank';
import {
  flaggedMeasures,
  initialState,
  measureStatus,
  reduce,
  spellMidi,
  type EditorAction,
  type EditorState,
} from '../editor';
import { headMidi } from '../melody';
import { scoreDocSchema, type NoteHead } from '../schema';

const run = (s: EditorState, ...as: EditorAction[]) => as.reduce(reduce, s);
const fresh = (instrument: Parameters<typeof blankScore>[0] = 'piano') => initialState(blankScore(instrument));
const headsAt = (s: EditorState, m = 0, e = 0): NoteHead[] => {
  const ev = s.doc.measures[m]!.events[e]!;
  return ev.kind === 'note' ? ev.heads : [];
};
const type = (s: EditorState, letters: string) =>
  letters.split('').reduce((st, l) => reduce(st, { type: 'insertNote', letter: l as 'C' }), s);

describe('entering notes', () => {
  it('inserts at the cursor and moves on', () => {
    const s = type(fresh(), 'CD');
    expect(s.doc.measures[0]!.events).toHaveLength(2);
    expect(s.cursor).toEqual({ measure: 0, event: 2 });
  });

  it('fills a measure and rolls to a new one', () => {
    const s = type(fresh(), 'CDEF');
    expect(s.doc.measures).toHaveLength(2);
    expect(s.cursor).toEqual({ measure: 1, event: 0 });
    expect(measureStatus(s.doc, 0)).toBe('ok');
  });

  it('rolls into the next measure that exists instead of making another', () => {
    let s = run(type(fresh(), 'CDEF'), { type: 'addMeasure' });
    expect(s.doc.measures).toHaveLength(3);
    s = run(s, { type: 'moveCursorTo', measure: 0, event: 4 }, { type: 'insertRest' });
    expect(s.doc.measures).toHaveLength(3);
    expect(s.cursor).toEqual({ measure: 1, event: 0 });
  });

  it('uses the chosen duration, dots, accidental and octave, then clears the accidental', () => {
    const s = run(
      fresh(),
      { type: 'setDuration', dur: '8' },
      { type: 'toggleDot' },
      { type: 'setAccidental', alter: 1 },
      { type: 'shiftOctave', by: 1 },
      { type: 'insertNote', letter: 'F' },
    );
    expect(s.doc.measures[0]!.events[0]).toMatchObject({
      kind: 'note',
      dur: '8',
      dots: 1,
      heads: [{ pitch: { letter: 'F', alter: 1, octave: 5 } }],
    });
    expect(s.accidental).toBe(0);
  });

  it('flags a measure that does not add up rather than refusing it', () => {
    const s = run(fresh(), { type: 'insertRest' });
    expect(measureStatus(s.doc, 0)).toBe('short');
    const over = run(
      fresh(),
      { type: 'setDuration', dur: 'w' },
      { type: 'insertRest' },
      { type: 'moveCursorTo', measure: 0, event: 0 },
      { type: 'insertRest' },
    );
    expect(measureStatus(over.doc, 0)).toBe('over');
    expect(flaggedMeasures(over.doc)).toEqual([0]);
  });

  it('does not flag the empty measure waiting at the end', () => {
    expect(flaggedMeasures(type(fresh(), 'CDEF').doc)).toEqual([]);
  });

  it('stacks a head onto a chord, once per pitch', () => {
    let s = run(type(fresh(), 'C'), { type: 'moveCursor', delta: -1 });
    s = run(
      s,
      { type: 'addHead', pitch: { letter: 'E', alter: 0, octave: 4 } },
      { type: 'addHead', pitch: { letter: 'E', alter: 0, octave: 4 } },
    );
    expect((s.doc.measures[0]!.events[0] as { heads: unknown[] }).heads).toHaveLength(2);
  });
});

describe('changing what is there', () => {
  it('changes the selected note’s duration and the next one’s', () => {
    const s = run(type(fresh(), 'C'), { type: 'moveCursor', delta: -1 }, { type: 'setDuration', dur: 'h' });
    expect(s.doc.measures[0]!.events[0]).toMatchObject({ dur: 'h' });
    expect(s.duration).toBe('h');
  });

  it('moves a note by a semitone, spelled for the key', () => {
    const s = run(type(fresh(), 'C'), { type: 'moveCursor', delta: -1 }, { type: 'shiftPitch', semitones: 1 });
    expect((s.doc.measures[0]!.events[0] as { heads: { pitch: unknown }[] }).heads[0]!.pitch).toEqual({
      letter: 'C',
      alter: 1,
      octave: 4,
    });
    const flat = initialState({ ...blankScore('piano'), meta: { ...blankScore('piano').meta, fifths: -2 } });
    const f = run(type(flat, 'C'), { type: 'moveCursor', delta: -1 }, { type: 'shiftPitch', semitones: 1 });
    expect((f.doc.measures[0]!.events[0] as { heads: { pitch: unknown }[] }).heads[0]!.pitch).toEqual({
      letter: 'D',
      alter: -1,
      octave: 4,
    });
  });

  it('puts a chord symbol on a note and clears it', () => {
    let s = run(type(fresh(), 'C'), { type: 'moveCursor', delta: -1 }, { type: 'addChord', symbol: ' Am7 ' });
    expect(s.doc.measures[0]!.events[0]).toMatchObject({ chord: 'Am7' });
    s = run(s, { type: 'addChord', symbol: '' });
    expect(s.doc.measures[0]!.events[0]).not.toHaveProperty('chord');
  });

  it('deletes the selected event, or the one before the cursor at the end', () => {
    const s = type(fresh(), 'CD');
    expect(run(s, { type: 'deleteEvent' }).doc.measures[0]!.events).toHaveLength(1);
    expect(run(s, { type: 'moveCursor', delta: -2 }, { type: 'deleteEvent' }).doc.measures[0]!.events).toHaveLength(1);
    expect(run(fresh(), { type: 'deleteEvent' }).doc.measures[0]!.events).toHaveLength(0);
  });
});

describe('ties', () => {
  it('ties the last note of a bar to the next bar’s note', () => {
    let s = type(fresh(), 'CDEF');
    s = type(s, 'F');
    s = run(s, { type: 'moveCursorTo', measure: 0, event: 3 }, { type: 'toggleTie' });
    const last = s.doc.measures[0]!.events[3] as { heads: { tieNext?: boolean }[] };
    expect(last.heads[0]!.tieNext).toBe(true);
    expect(s.doc.measures[1]!.events).toHaveLength(1);
    expect(scoreDocSchema.safeParse(s.doc).success).toBe(true);
  });

  it('toggles it off again, leaving no tieNext key', () => {
    const s = run(type(fresh(), 'C'), { type: 'moveCursor', delta: -1 }, { type: 'toggleTie' }, { type: 'toggleTie' });
    expect((s.doc.measures[0]!.events[0] as { heads: object[] }).heads[0]).not.toHaveProperty('tieNext');
  });
});

describe('tab', () => {
  it('sets the pitch from the string, fret, tuning and capo', () => {
    const g = fresh('guitar');
    const s = run(g, { type: 'setFret', string: 1, fret: 5 });
    expect(headsAt(s)[0]!.tab).toEqual({ string: 1, fret: 5 });
    expect(headMidi(headsAt(s)[0]!)).toBe(64 + 5);
    const capo = run(run(g, { type: 'setMeta', patch: { capo: 2 } }), { type: 'setFret', string: 6, fret: 0 });
    expect(headMidi(headsAt(capo)[0]!)).toBe(42);
  });

  it('replaces the fret on a selected note’s own string and adds a head on another', () => {
    let s = run(fresh('guitar'), { type: 'setFret', string: 2, fret: 3 }, { type: 'moveCursor', delta: -1 });
    s = run(s, { type: 'setFret', string: 2, fret: 5 });
    expect((s.doc.measures[0]!.events[0] as { heads: unknown[] }).heads).toHaveLength(1);
    s = run(s, { type: 'setFret', string: 3, fret: 0 });
    expect((s.doc.measures[0]!.events[0] as { heads: unknown[] }).heads).toHaveLength(2);
  });

  it('refuses a string or fret out of range and changes nothing', () => {
    const g = fresh('guitar');
    for (const bad of [
      { string: 0, fret: 1 },
      { string: 7, fret: 1 },
      { string: 1, fret: -1 },
      { string: 1, fret: 31 },
      { string: 1, fret: 1.5 },
    ]) {
      expect(run(g, { type: 'setFret', ...bad })).toBe(g);
    }
  });

  it('drops tab positions on strings a new tuning no longer has', () => {
    const g = run(fresh('guitar'), { type: 'setFret', string: 6, fret: 0 });
    const four = run(g, { type: 'setMeta', patch: { tuning: [28, 33, 38, 43] } });
    expect((four.doc.measures[0]!.events[0] as { heads: { tab?: unknown }[] }).heads[0]!.tab).toBeUndefined();
  });
});

describe('cursor', () => {
  it('walks events, then measure ends, in both directions, and stops at the ends', () => {
    let s = run(type(fresh(), 'CDEF'), { type: 'moveCursorTo', measure: 0, event: 0 });
    s = run(s, { type: 'moveCursor', delta: 4 });
    expect(s.cursor).toEqual({ measure: 0, event: 4 });
    s = run(s, { type: 'moveCursor', delta: 1 });
    expect(s.cursor).toEqual({ measure: 1, event: 0 });
    s = run(s, { type: 'moveCursor', delta: 99 });
    expect(s.cursor).toEqual({ measure: 1, event: 0 });
    s = run(s, { type: 'moveCursor', delta: -99 });
    expect(s.cursor).toEqual({ measure: 0, event: 0 });
  });

  it('clamps a pick to the score', () => {
    expect(run(fresh(), { type: 'moveCursorTo', measure: 9, event: 9 }).cursor).toEqual({ measure: 0, event: 0 });
  });
});

describe('measures', () => {
  it('adds one after the current and deletes the current, never the last', () => {
    let s = run(fresh(), { type: 'addMeasure' });
    expect(s.doc.measures).toHaveLength(2);
    expect(s.cursor.measure).toBe(1);
    s = run(s, { type: 'deleteMeasure' });
    expect(s.doc.measures).toHaveLength(1);
    expect(run(s, { type: 'deleteMeasure' })).toBe(s);
  });
});

describe('undo and redo', () => {
  it('restores the score and the cursor exactly, and redo reapplies', () => {
    const base = fresh();
    const s = type(base, 'CDEF');
    const back = run(s, { type: 'undo' }, { type: 'undo' }, { type: 'undo' }, { type: 'undo' });
    expect(back.doc).toBe(base.doc);
    expect(back.cursor).toEqual(base.cursor);
    const fwd = run(back, { type: 'redo' }, { type: 'redo' }, { type: 'redo' }, { type: 'redo' });
    expect(fwd.doc).toEqual(s.doc);
  });

  it('clears redo on a new edit and does not record cursor moves or input choices', () => {
    let s = type(fresh(), 'C');
    s = run(s, { type: 'undo' });
    expect(s.future).toHaveLength(1);
    const pastLen = s.past.length;
    s = run(s, { type: 'moveCursor', delta: 1 }, { type: 'setDuration', dur: 'h' });
    expect(s.past).toHaveLength(pastLen);
    s = run(s, { type: 'insertRest' });
    expect(s.future).toHaveLength(0);
  });

  it('is a no-op with nothing to undo or redo', () => {
    const s = fresh();
    expect(run(s, { type: 'undo' })).toBe(s);
    expect(run(s, { type: 'redo' })).toBe(s);
  });

  it('keeps at most 100 steps', () => {
    let s = fresh();
    for (let i = 0; i < 130; i++) s = run(s, { type: 'insertRest' }, { type: 'deleteEvent' });
    expect(s.past.length).toBeLessThanOrEqual(100);
  });
});

describe('saving', () => {
  it('is dirty until marked saved, and clean again after undoing back to the saved score', () => {
    let s = type(fresh(), 'C');
    expect(s.doc !== s.saved).toBe(true);
    s = run(s, { type: 'markSaved' });
    expect(s.doc).toBe(s.saved);
    s = run(s, { type: 'insertRest' });
    expect(s.doc !== s.saved).toBe(true);
    s = run(s, { type: 'undo' });
    expect(s.doc).toBe(s.saved);
  });
});

describe('saving while editing', () => {
  it('marks the score that was sent as saved, so a later edit stays unsaved', () => {
    const sent = type(fresh(), 'C');
    const later = run(sent, { type: 'insertRest' }, { type: 'markSaved', doc: sent.doc });
    expect(later.saved).toBe(sent.doc);
    expect(later.doc !== later.saved).toBe(true);
  });
});

describe('caps', () => {
  it('refuses an edit that would break the score’s limits and keeps the old one', () => {
    let s = fresh();
    s = {
      ...s,
      doc: {
        ...s.doc,
        measures: [
          {
            events: Array.from({ length: 64 }, () => ({ kind: 'rest' as const, dur: '64' as const, dots: 0 as const })),
          },
        ],
      },
    };
    expect(run(s, { type: 'moveCursorTo', measure: 0, event: 64 }, { type: 'insertRest' }).doc).toBe(s.doc);
  });
});

describe('spellMidi', () => {
  it('spells middle C and its neighbours, sharps by default and flats in a flat key', () => {
    expect(spellMidi(60, 0)).toEqual({ letter: 'C', alter: 0, octave: 4 });
    expect(spellMidi(61, 0)).toEqual({ letter: 'C', alter: 1, octave: 4 });
    expect(spellMidi(61, -1)).toEqual({ letter: 'D', alter: -1, octave: 4 });
    expect(spellMidi(71, 0)).toEqual({ letter: 'B', alter: 0, octave: 4 });
    expect(spellMidi(72, 0)).toEqual({ letter: 'C', alter: 0, octave: 5 });
  });
});
