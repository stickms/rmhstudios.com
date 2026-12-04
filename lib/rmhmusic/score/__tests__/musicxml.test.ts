import { describe, expect, it } from 'vitest';
import { MusicXmlError, parseMusicXml, toMusicXml } from '../musicxml';
import { scoreDocSchema, type ScoreDoc } from '../schema';

const doc: ScoreDoc = {
  v: 1,
  meta: {
    fifths: 2,
    beats: 3,
    beatType: 4,
    bpm: 100,
    pickup: 0,
    tuning: [40, 45, 50, 55, 59, 64],
    capo: 0,
    clef: 'treble',
    display: 'both',
  },
  measures: [
    {
      events: [
        {
          kind: 'note',
          heads: [{ pitch: { letter: 'F', alter: 1, octave: 4 }, tab: { string: 1, fret: 2 }, tieNext: true }],
          dur: 'q',
          dots: 1,
          chord: 'Am7',
        },
        {
          kind: 'note',
          heads: [{ pitch: { letter: 'F', alter: 1, octave: 4 }, tab: { string: 1, fret: 2 } }],
          dur: '8',
          dots: 0,
        },
        { kind: 'rest', dur: 'q', dots: 0 },
      ],
    },
    {
      events: [
        {
          kind: 'note',
          heads: [{ pitch: { letter: 'C', alter: 0, octave: 4 } }, { pitch: { letter: 'E', alter: -1, octave: 4 } }],
          dur: 'h',
          dots: 1,
        },
      ],
    },
  ],
};

describe('MusicXML', () => {
  it('round-trips pitches, durations, ties, rests, chords, key, meter and tuning', () => {
    const { doc: back, warnings } = parseMusicXml(toMusicXml(doc, { title: 'T & <U>', composer: 'C' }));
    expect(warnings).toEqual([]);
    expect(back).toEqual(doc);
    expect(scoreDocSchema.safeParse(back).success).toBe(true);
  });

  it('uses the first part of a multi-part file and says so', () => {
    const xml = toMusicXml(doc, { title: 't', composer: 'c' }).replace(
      '</part>',
      '</part><part id="P2"><measure number="1"/></part>',
    );
    const r = parseMusicXml(xml);
    expect(r.warnings.join(' ')).toMatch(/2 parts/);
    expect(r.doc.measures).toHaveLength(2);
  });

  it('refuses a DOCTYPE or entity declaration, a huge file and deep nesting', () => {
    const bomb = '<?xml version="1.0"?><!DOCTYPE s [<!ENTITY a "aaaa"><!ENTITY b "&a;&a;&a;">]><score-partwise/>';
    expect(() => parseMusicXml(bomb)).toThrow(MusicXmlError);
    expect(() => parseMusicXml('<a>' + ' '.repeat(2 * 1024 * 1024) + '</a>')).toThrow(MusicXmlError);
    expect(() => parseMusicXml('<a>'.repeat(100) + '</a>'.repeat(100))).toThrow(MusicXmlError);
  });

  it('rejects malformed or non-partwise XML', () => {
    expect(() => parseMusicXml('<score-partwise><part></score-partwise>')).toThrow(MusicXmlError);
    expect(() => parseMusicXml('<score-timewise/>')).toThrow(MusicXmlError);
  });

  it('warns about what it cannot keep instead of dropping it silently', () => {
    const xml = `<score-partwise><part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
      <note><grace/><pitch><step>C</step><octave>5</octave></pitch><type>eighth</type></note>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note></measure></part></score-partwise>`;
    const r = parseMusicXml(xml);
    expect(r.warnings.join(' ')).toMatch(/grace/);
    expect(r.doc.measures[0]!.events).toHaveLength(1);
  });

  it('derives a length from <duration> when <type> is missing', () => {
    const xml = `<score-partwise><part id="P1"><measure number="1"><attributes><divisions>2</divisions></attributes>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>3</duration></note></measure></part></score-partwise>`;
    const e = parseMusicXml(xml).doc.measures[0]!.events[0]!;
    expect([e.dur, e.dots]).toEqual(['q', 1]);
  });

  describe('ties', () => {
    const note = (letter: 'C' | 'D', tieNext?: boolean) =>
      ({
        kind: 'note',
        heads: [{ pitch: { letter, alter: 0, octave: 4 }, ...(tieNext ? { tieNext: true } : {}) }],
        dur: 'w',
        dots: 0,
      }) as const;
    const meta = { ...doc.meta, beats: 4, beatType: 4 };
    const xmlOf = (events: (typeof doc.measures)[number]['events'][]) =>
      toMusicXml({ ...doc, meta, measures: events.map((e) => ({ events: e })) }, { title: 't', composer: 'c' });

    it('writes a stop on the note a tie lands on, over the barline, and round-trips it', () => {
      const xml = xmlOf([[note('C', true)], [note('C', true)], [note('C')]]);
      expect(xml.match(/<tie type="start"\/>/g)).toHaveLength(2);
      expect(xml.match(/<tie type="stop"\/>/g)).toHaveLength(2);
      expect(xml.match(/<tied type="stop"\/>/g)).toHaveLength(2);
      // The middle note stops the first tie and starts the next, stop first, straight after its duration.
      expect(xml).toContain('<duration>64</duration><tie type="stop"/><tie type="start"/><type>whole</type>');
      const back = parseMusicXml(xml).doc;
      expect(back.measures.map((m) => m.events[0]!.kind === 'note' && !!m.events[0]!.heads[0]!.tieNext)).toEqual([
        true,
        true,
        false,
      ]);
    });

    it('writes no tie that has nothing to land on', () => {
      const xml = xmlOf([[note('C', true)], [note('D')]]);
      expect(xml).not.toContain('type="start"/><type');
      expect(xml).not.toMatch(/<tie |<tied /);
    });
  });
});
