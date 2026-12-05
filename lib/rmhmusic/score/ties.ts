/**
 * Which tied heads connect to which, across the whole score. A head with `tieNext` is tied to the same pitch in the
 * very next event: the next one in its measure, or the first of the next measure when it is the measure's last
 * (a tie over the barline). Nothing is tied across a rest or an empty measure. Pure, so the renderer and the tests
 * agree; `components/rmhmusic/score/draw.ts` draws what this finds.
 */
import type { NoteHead, ScoreDoc } from './schema';

export interface TieEnd {
  measure: number;
  event: number;
  head: number;
}
export interface TiePair {
  from: TieEnd;
  to: TieEnd;
}

function samePitch(a: NoteHead, b: NoteHead): boolean {
  return a.pitch.letter === b.pitch.letter && a.pitch.alter === b.pitch.alter && a.pitch.octave === b.pitch.octave;
}

export function tiePairs(doc: ScoreDoc): TiePair[] {
  const pairs: TiePair[] = [];
  doc.measures.forEach((measure, m) => {
    measure.events.forEach((e, i) => {
      if (e.kind !== 'note') return;
      const sameMeasure = measure.events[i + 1];
      const next = sameMeasure
        ? { measure: m, event: i + 1, e: sameMeasure }
        : (() => {
            const first = doc.measures[m + 1]?.events[0];
            return first ? { measure: m + 1, event: 0, e: first } : null;
          })();
      if (!next || next.e.kind !== 'note') return;
      const target = next.e;
      e.heads.forEach((h, head) => {
        if (!h.tieNext) return;
        const toHead = target.heads.findIndex((n) => samePitch(n, h));
        if (toHead >= 0)
          pairs.push({
            from: { measure: m, event: i, head },
            to: { measure: next.measure, event: next.event, head: toHead },
          });
      });
    });
  });
  return pairs;
}
