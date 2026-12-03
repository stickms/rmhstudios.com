/**
 * Words for the editor: literal `t()` keys (the extractor reads literals), shared by the toolbar and the
 * screen-reader announcements.
 */
import type { TFunction } from 'i18next';
import type { Cursor } from '@/lib/rmhmusic/score/editor';
import type { Duration, NoteHead, ScoreDoc } from '@/lib/rmhmusic/score/schema';

type T = TFunction;

export function durationName(t: T, d: Duration): string {
  switch (d) {
    case 'w':
      return t('dur-w', { ns: 'c-rmhmusic', defaultValue: 'Whole' });
    case 'h':
      return t('dur-h', { ns: 'c-rmhmusic', defaultValue: 'Half' });
    case 'q':
      return t('dur-q', { ns: 'c-rmhmusic', defaultValue: 'Quarter' });
    case '8':
      return t('dur-8', { ns: 'c-rmhmusic', defaultValue: 'Eighth' });
    case '16':
      return t('dur-16', { ns: 'c-rmhmusic', defaultValue: 'Sixteenth' });
    case '32':
      return t('dur-32', { ns: 'c-rmhmusic', defaultValue: 'Thirty-second' });
    case '64':
      return t('dur-64', { ns: 'c-rmhmusic', defaultValue: 'Sixty-fourth' });
  }
}

/** "C♯4": the letter, any accidental, the octave. Proper note names are the same in every language. */
export function pitchLabel(p: NoteHead['pitch']): string {
  return `${p.letter}${p.alter === 1 ? '♯' : p.alter === -1 ? '♭' : ''}${p.octave}`;
}

/** What the live region says when the cursor moves: where it is and what it is on. */
export function describeCursor(t: T, doc: ScoreDoc, c: Cursor): string {
  const measure = c.measure + 1;
  const ev = doc.measures[c.measure]?.events[c.event];
  if (!ev)
    return t('cursor-end', { ns: 'c-rmhmusic', measure, defaultValue: 'Measure {{measure}}, end. Ready to write.' });
  const dur = durationName(t, ev.dur);
  if (ev.kind === 'rest')
    return t('cursor-rest', { ns: 'c-rmhmusic', measure, dur, defaultValue: 'Measure {{measure}}, {{dur}} rest' });
  const notes = ev.heads.map((h) => pitchLabel(h.pitch)).join(', ');
  return t('cursor-note', {
    ns: 'c-rmhmusic',
    measure,
    dur,
    notes,
    defaultValue: 'Measure {{measure}}, {{dur}} note {{notes}}',
  });
}
