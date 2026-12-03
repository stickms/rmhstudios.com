/**
 * The member-song score document (`ScoreDoc`): one part, versioned JSON, validated here before it is
 * stored or drawn. Client-safe (zod only). The caps are the ones the songbook design fixes: a song is
 * at most 400 measures, a measure 64 events, a chord 12 heads.
 */
import { z } from 'zod';

export const MAX_MEASURES = 400;
export const MAX_EVENTS_PER_MEASURE = 64;
export const MAX_HEADS = 12;

const letter = z.enum(['C', 'D', 'E', 'F', 'G', 'A', 'B']);
const duration = z.enum(['w', 'h', 'q', '8', '16', '32', '64']);
const dots = z.union([z.literal(0), z.literal(1), z.literal(2)]);

const noteHead = z.strictObject({
  pitch: z.strictObject({
    letter,
    alter: z.union([z.literal(-1), z.literal(0), z.literal(1)]),
    octave: z.number().int().min(0).max(8),
  }),
  /** String 1 is the highest-sounding string. */
  tab: z.strictObject({ string: z.number().int().min(1).max(8), fret: z.number().int().min(0).max(30) }).optional(),
  /** Tied to the same pitch in the next note event. */
  tieNext: z.boolean().optional(),
});

const tuplet = z.strictObject({ actual: z.number().int().min(2).max(13), normal: z.number().int().min(1).max(13) });

const noteEvent = z.strictObject({
  kind: z.literal('note'),
  heads: z.array(noteHead).min(1).max(MAX_HEADS),
  dur: duration,
  dots,
  tuplet: tuplet.optional(),
  chord: z.string().max(16).optional(),
});

const restEvent = z.strictObject({
  kind: z.literal('rest'),
  dur: duration,
  dots,
  tuplet: tuplet.optional(),
});

export const scoreEventSchema = z.discriminatedUnion('kind', [noteEvent, restEvent]);

export const scoreDocSchema = z.strictObject({
  v: z.literal(1),
  meta: z.strictObject({
    /** Key signature: sharps (positive) or flats (negative), −7 to 7. */
    fifths: z.number().int().min(-7).max(7),
    beats: z.number().int().min(1).max(16),
    beatType: z.union([z.literal(2), z.literal(4), z.literal(8), z.literal(16)]),
    bpm: z.number().int().min(20).max(300),
    /** Quarter-note beats of an opening partial bar (an upbeat), or 0. */
    pickup: z.number().min(0).max(16),
    /** MIDI pitch of each open string, lowest first (standard guitar: 40, 45, 50, 55, 59, 64). */
    tuning: z.array(z.number().int().min(0).max(127)).min(4).max(8),
    capo: z.number().int().min(0).max(12),
    clef: z.enum(['treble', 'treble8', 'bass']),
    display: z.enum(['staff', 'tab', 'both']),
  }),
  measures: z
    .array(z.strictObject({ events: z.array(scoreEventSchema).max(MAX_EVENTS_PER_MEASURE) }))
    .min(1)
    .max(MAX_MEASURES),
});

export type ScoreDoc = z.infer<typeof scoreDocSchema>;
export type ScoreEvent = z.infer<typeof scoreEventSchema>;
export type NoteHead = z.infer<typeof noteHead>;
export type Duration = z.infer<typeof duration>;
