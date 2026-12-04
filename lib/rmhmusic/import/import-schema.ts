/**
 * Sheet-music import: the request body and the quota shape. Client-safe (zod only). A page arrives as 1 to 8
 * horizontal strips (the browser cuts a page into lines), each a PNG/JPEG/WebP data URL.
 */
import { z } from 'zod';
import { INSTRUMENTS } from '@/lib/rmhmusic/songbook/songbook-schema';
import { scoreDocSchema } from '@/lib/rmhmusic/score/schema';

export const MAX_STRIPS = 8;
/** One strip's data URL, in characters (about 1.5 MB of image). */
export const MAX_STRIP_CHARS = 2_000_000;

const strip = z
  .string()
  .max(MAX_STRIP_CHARS)
  .regex(/^data:image\/(?:png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/);

export const importPageBody = z.object({
  strips: z.array(strip).min(1).max(MAX_STRIPS),
  instrument: z.enum(INSTRUMENTS).default('guitar'),
  /** A hint ("this is guitar tab", "bar 12 is wrong"); with `previous`, a re-run that corrects it. */
  note: z.string().trim().max(300).optional(),
  /** The last result being corrected (a "Change" re-run). */
  previous: scoreDocSchema.optional(),
});

export type ImportQuota = {
  /** Pages imported this month, retries after invalid output not counted. */
  used: number;
  /** The tier's monthly page cap; null when unlimited (admins). */
  limit: number | null;
  /** Pages left; null when unlimited. */
  left: number | null;
};

export type ImportResult = {
  doc: z.infer<typeof scoreDocSchema>;
  /** Things the model said it could not read (it is told to report rather than guess). */
  warnings: string[];
  quota: ImportQuota;
};
