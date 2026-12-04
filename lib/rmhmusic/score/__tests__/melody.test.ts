import { describe, expect, it } from 'vitest';
import { notesOf, songBeats } from '@/lib/rmhmusic/learn/songs/score';
import { eventBeats, keyOfFifths, scoreToSong } from '../melody';
import type { Duration, ScoreDoc, ScoreEvent } from '../schema';

const META: ScoreDoc['meta'] = {
  fifths: 0,
  beats: 4,
  beatType: 4,
  bpm: 90,
  pickup: 0,
  tuning: [40, 45, 50, 55, 59, 64],
  capo: 0,
  clef: 'treble',
  display: 'staff',
};
const N = (
  letter: 'C' | 'D' | 'E' | 'G',
  octave: number,
  dur: Duration,
  extra: { tie?: boolean; dots?: 0 | 1 } = {},
): ScoreEvent => ({
  kind: 'note',
  heads: [{ pitch: { letter, alter: 0, octave }, ...(extra.tie ? { tieNext: true } : {}) }],
  dur,
  dots: extra.dots ?? 0,
});
const R = (dur: Duration): ScoreEvent => ({ kind: 'rest', dur, dots: 0 });
const doc = (...bars: ScoreEvent[][]): ScoreDoc => ({ v: 1, meta: META, measures: bars.map((events) => ({ events })) });
const info = { id: 'x', title: 'T', composer: 'C' };

describe('eventBeats', () => {
  it('counts quarter-note beats', () => {
    expect(eventBeats({ dur: 'q', dots: 0 })).toBe(1);
    expect(eventBeats({ dur: 'q', dots: 1 })).toBe(1.5);
    expect(eventBeats({ dur: 'h', dots: 2 })).toBe(3.5);
    expect(eventBeats({ dur: '8', dots: 0, tuplet: { actual: 3, normal: 2 } })).toBeCloseTo(1 / 3);
  });
});

describe('scoreToSong', () => {
  it('joins tied notes, also across a barline', () => {
    const song = scoreToSong(
      doc([N('C', 4, 'h'), N('E', 4, 'h', { tie: true })], [N('E', 4, 'h'), N('G', 4, 'h')]),
      info,
    )!;
    const notes = notesOf(song);
    expect(notes.map((n) => n.beats)).toEqual([2, 4, 2]);
    expect(notes.map((n) => n.onset)).toEqual([0, 2, 6]);
  });

  it('turns rests into a gap before the next note', () => {
    const song = scoreToSong(doc([N('C', 4, 'q'), R('q'), R('8'), N('D', 4, 'q')]), info)!;
    const notes = notesOf(song);
    expect(notes.map((n) => n.onset)).toEqual([0, 2.5]);
    expect(songBeats(song)).toBe(3.5);
  });

  it('plays the highest head of a chord', () => {
    const chord: ScoreEvent = {
      kind: 'note',
      heads: [
        { pitch: { letter: 'C', alter: 0, octave: 4 } },
        { pitch: { letter: 'G', alter: 0, octave: 4 } },
        { pitch: { letter: 'E', alter: 0, octave: 4 } },
      ],
      dur: 'q',
      dots: 0,
    };
    expect(notesOf(scoreToSong(doc([chord]), info)!)[0]?.written).toBe(67);
  });

  it('has no line when the score is only rests', () => {
    expect(scoreToSong(doc([R('w')]), info)).toBeNull();
  });

  it('plays a one-note score', () => {
    expect(notesOf(scoreToSong(doc([N('C', 4, 'w')]), info)!)).toHaveLength(1);
  });

  it('reads 6/8 as three quarter-note beats and a key past the old seven', () => {
    const six = { ...doc([N('C', 4, 'q', { dots: 1 })]), meta: { ...META, beats: 6, beatType: 8 as const, fifths: 4 } };
    const song = scoreToSong(six, info)!;
    expect(song.beatsPerBar).toBe(3);
    expect(song.key).toBe('E');
    expect(keyOfFifths(-7)).toBe('Cb');
  });
});
