/**
 * Transcribed notes → a draft `ScoreDoc`. Pure and client-safe. The notes come from audio (Basic Pitch), so they are
 * a guess: a single line of chords and rests, quantised to a sixteenth-note grid at a tempo the member gives, in
 * one meter. Notes that overlap are cut at the next onset (the "top line" of what was heard), simultaneous onsets
 * become a chord of at most `MAX_CHORD` heads, and a note longer than a bar is tied across it. The member then edits
 * the draft in the score editor.
 */
import { spellMidi } from '@/lib/rmhmusic/score/editor';
import {
  MAX_EVENTS_PER_MEASURE,
  MAX_MEASURES,
  type Duration,
  type ScoreDoc,
  type ScoreEvent,
} from '@/lib/rmhmusic/score/schema';

export interface HeardNote {
  startSec: number;
  durSec: number;
  midi: number;
  /** 0 to 1. */
  amp: number;
}

export interface DraftOptions {
  bpm: number;
  beats: number;
  beatType: 2 | 4 | 8 | 16;
  instrument: 'guitar' | 'bass' | 'ukulele' | 'piano' | 'voice' | 'other';
  tuning: number[];
}

const MAX_CHORD = 4;
const MIN_AMP = 0.2;
const LOW = 28;
const HIGH = 96;
/** A sixteenth is the grid; these are the lengths, in sixteenths, a single note value can have, longest first. */
const VALUES: { units: number; dur: Duration; dots: 0 | 1 | 2 }[] = [
  { units: 16, dur: 'w', dots: 0 },
  { units: 12, dur: 'h', dots: 1 },
  { units: 8, dur: 'h', dots: 0 },
  { units: 6, dur: 'q', dots: 1 },
  { units: 4, dur: 'q', dots: 0 },
  { units: 3, dur: '8', dots: 1 },
  { units: 2, dur: '8', dots: 0 },
  { units: 1, dur: '16', dots: 0 },
];

interface Slot {
  /** Start and end in grid units. */
  s: number;
  e: number;
  midis: number[];
}

/** The heard notes as non-overlapping slots: quantised, grouped by onset, each cut at the next onset. */
function toSlots(notes: readonly HeardNote[], unitSec: number): Slot[] {
  const kept = notes
    .filter((n) => n.amp >= MIN_AMP && n.midi >= LOW && n.midi <= HIGH && n.durSec > 0)
    .map((n) => {
      const s = Math.max(0, Math.round(n.startSec / unitSec));
      return { s, e: Math.max(s + 1, Math.round((n.startSec + n.durSec) / unitSec)), midi: n.midi, amp: n.amp };
    })
    .sort((a, b) => a.s - b.s || b.amp - a.amp);
  const groups = new Map<number, typeof kept>();
  for (const n of kept) groups.set(n.s, [...(groups.get(n.s) ?? []), n]);
  const starts = [...groups.keys()].sort((a, b) => a - b);
  const first = starts[0] ?? 0;
  return starts.map((s, i) => {
    const g = groups.get(s)!;
    const chord = g.slice(0, MAX_CHORD);
    const next = starts[i + 1] ?? Infinity;
    const end = Math.min(next, Math.min(...chord.map((n) => n.e)));
    // Drop the leading silence so the draft starts on the first note.
    return { s: s - first, e: end - first, midis: [...new Set(chord.map((n) => n.midi))].sort((a, b) => a - b) };
  });
}

/** Cut `[from, to)` at barlines, then each piece into note values, longest first. */
function pieces(from: number, to: number, bar: number): number[] {
  const out: number[] = [];
  let at = from;
  while (at < to) {
    const stop = Math.min(to, (Math.floor(at / bar) + 1) * bar);
    let left = stop - at;
    while (left > 0) {
      const v = VALUES.find((x) => x.units <= left)!;
      out.push(v.units);
      left -= v.units;
    }
    at = stop;
  }
  return out;
}

export function notesToDraft(notes: readonly HeardNote[], o: DraftOptions): ScoreDoc {
  const unitSec = 60 / o.bpm / 4;
  const bar = Math.max(1, Math.round((o.beats * 16) / o.beatType));
  const slots = toSlots(notes, unitSec);
  // A guitar is written an octave above where it sounds (treble8), so a heard C3 is drawn, and stored, as C4.
  const guitar = o.instrument === 'guitar';
  const written = guitar ? 12 : 0;

  // The timeline as a flat list of events with their grid positions, then dealt into measures.
  const flat: { at: number; units: number; event: ScoreEvent }[] = [];
  let cursor = 0;
  const push = (from: number, to: number, make: (last: boolean) => Omit<ScoreEvent, 'dur' | 'dots'>) => {
    const sizes = pieces(from, to, bar);
    let at = from;
    sizes.forEach((units, i) => {
      const v = VALUES.find((x) => x.units === units)!;
      flat.push({ at, units, event: { ...make(i === sizes.length - 1), dur: v.dur, dots: v.dots } as ScoreEvent });
      at += units;
    });
  };
  for (const slot of slots) {
    if (slot.s > cursor) push(cursor, slot.s, () => ({ kind: 'rest' }));
    const end = Math.max(slot.e, slot.s + 1);
    push(slot.s, end, (last) => ({
      kind: 'note',
      heads: slot.midis.map((m) => ({ pitch: spellMidi(m + written, 0), ...(last ? {} : { tieNext: true }) })),
    }));
    cursor = end;
  }
  // Pad the last bar with a rest so it adds up.
  const total = Math.max(bar, Math.ceil(cursor / bar) * bar);
  if (cursor < total) push(cursor, total, () => ({ kind: 'rest' }));

  const measures: ScoreDoc['measures'] = [];
  for (const f of flat) {
    const index = Math.floor(f.at / bar);
    while (measures.length <= index) measures.push({ events: [] });
    const m = measures[index]!;
    if (m.events.length < MAX_EVENTS_PER_MEASURE) m.events.push(f.event);
  }
  const stringed = o.instrument === 'guitar' || o.instrument === 'bass' || o.instrument === 'ukulele';
  return {
    v: 1,
    meta: {
      fifths: 0,
      beats: o.beats,
      beatType: o.beatType,
      bpm: Math.max(20, Math.min(300, Math.round(o.bpm))),
      pickup: 0,
      tuning: o.tuning,
      capo: 0,
      clef: guitar ? 'treble8' : o.instrument === 'bass' ? 'bass' : 'treble',
      display: stringed ? 'both' : 'staff',
    },
    measures: measures.slice(0, MAX_MEASURES),
  };
}
