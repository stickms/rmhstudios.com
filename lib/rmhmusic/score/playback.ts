/**
 * What a score sounds like in time — pure, client-safe. `buildTimeline` turns a score into entries, one
 * per event, each with the notes that start there and how long they ring; the player
 * (`playback-engine.ts`) schedules them and the cursor follows them.
 *
 * - **Time** is in quarter-note beats from the start (`atBeat`); tempo turns beats into milliseconds
 *   (`beatMs`), so changing the tempo or the speed only rescales time.
 * - **Ties:** a tied note sounds once, for the length of the whole tie (also across a barline); the tied-to
 *   event still has an entry so the cursor moves, but it starts no note.
 * - **Rests** have an entry with no notes. A chord starts all its heads together.
 * - **Pitch** is the sounding pitch: a `treble8` clef (guitar written an octave up) sounds an octave lower.
 */
import { eventBeats, headMidi } from './melody';
import type { ScoreDoc } from './schema';

export interface TimelineNote {
  midi: number;
  /** Quarter-note beats the note rings, a tie's whole length. */
  beats: number;
}

export interface TimelineEntry {
  atBeat: number;
  beats: number;
  notes: TimelineNote[];
  measure: number;
  event: number;
}

export function buildTimeline(doc: ScoreDoc): TimelineEntry[] {
  const shift = doc.meta.clef === 'treble8' ? -12 : 0;
  const out: TimelineEntry[] = [];
  /** Notes tied forward: the sounding note, by pitch, that the next note event may continue. */
  let open = new Map<number, TimelineNote>();
  let at = 0;
  doc.measures.forEach((m, measure) => {
    m.events.forEach((e, event) => {
      const beats = eventBeats(e);
      const entry: TimelineEntry = { atBeat: at, beats, notes: [], measure, event };
      if (e.kind === 'rest') {
        open = new Map();
      } else {
        const next = new Map<number, TimelineNote>();
        for (const h of e.heads) {
          const midi = headMidi(h) + shift;
          const held = open.get(midi);
          let note: TimelineNote;
          if (held) {
            held.beats += beats;
            note = held;
          } else {
            note = { midi, beats };
            entry.notes.push(note);
          }
          if (h.tieNext) next.set(midi, note);
        }
        open = next;
      }
      out.push(entry);
      at += beats;
    });
  });
  return out;
}

export function totalBeats(tl: readonly TimelineEntry[]): number {
  const last = tl.at(-1);
  return last ? last.atBeat + last.beats : 0;
}

/** Milliseconds in one quarter-note beat at `bpm`, played at `scale` times the written speed. */
export function beatMs(bpm: number, scale = 1): number {
  return 60000 / (bpm * scale);
}

/** The entry for an event, or the first entry after it when it has none (an empty measure), or -1. */
export function indexOfEvent(tl: readonly TimelineEntry[], measure: number, event: number): number {
  const exact = tl.findIndex((t) => t.measure === measure && t.event === event);
  if (exact >= 0) return exact;
  return tl.findIndex((t) => t.measure > measure || (t.measure === measure && t.event > event));
}

/** The entries of one measure as an inclusive index range, or null when it has no events. */
export function measureRange(tl: readonly TimelineEntry[], measure: number): { from: number; to: number } | null {
  const from = tl.findIndex((t) => t.measure === measure);
  if (from < 0) return null;
  let to = from;
  while (tl[to + 1]?.measure === measure) to++;
  return { from, to };
}
