/**
 * A blank score to start a song from: one empty measure in 4/4 at 90 bpm, with the staff, the tab or
 * both showing, whichever suits the instrument. Pure and client-safe.
 */
import type { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';
import type { ScoreDoc } from './schema';

type Instrument = (typeof INSTRUMENTS)[number];

/** Open-string MIDI pitches, lowest first. */
const TUNINGS: Record<Instrument, number[]> = {
  guitar: [40, 45, 50, 55, 59, 64],
  bass: [28, 33, 38, 43],
  ukulele: [67, 60, 64, 69],
  piano: [40, 45, 50, 55, 59, 64],
  voice: [40, 45, 50, 55, 59, 64],
  other: [40, 45, 50, 55, 59, 64],
};

export function blankScore(instrument: Instrument): ScoreDoc {
  const stringed = instrument === 'guitar' || instrument === 'bass' || instrument === 'ukulele';
  return {
    v: 1,
    meta: {
      fifths: 0,
      beats: 4,
      beatType: 4,
      bpm: 90,
      pickup: 0,
      tuning: TUNINGS[instrument],
      capo: 0,
      clef: instrument === 'bass' ? 'bass' : 'treble',
      display: stringed ? 'both' : 'staff',
    },
    measures: [{ events: [] }],
  };
}
