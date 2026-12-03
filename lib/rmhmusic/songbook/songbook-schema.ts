/**
 * Zod schemas for the songbook endpoints (`songbook.contract.ts`). Client-safe. The rules behind them
 * (who may see a song, the per-tier cap, the attestation) are `songbook.server.ts`.
 */
import { z } from 'zod';
import { scoreDocSchema } from '@/lib/rmhmusic/score/schema';

export const INSTRUMENTS = ['guitar', 'bass', 'piano', 'voice', 'ukulele', 'other'] as const;
export const SONG_SOURCES = ['editor', 'image', 'musicxml', 'audio'] as const;
export const VISIBILITIES = ['private', 'public'] as const;

const title = z.string().trim().min(1).max(120);
const composer = z.string().trim().max(120);
const tags = z
  .array(z.string().trim().toLowerCase().min(1).max(24))
  .max(8)
  .transform((t) => [...new Set(t)]);

export const createSongBody = z.object({
  title,
  composer: composer.default(''),
  instrument: z.enum(INSTRUMENTS).default('guitar'),
  tags: tags.default([]),
  score: scoreDocSchema,
  source: z.enum(SONG_SOURCES).default('editor'),
});

/** Every field optional; `visibility: 'public'` also needs `attested: true`. */
export const updateSongBody = z.object({
  title: title.optional(),
  composer: composer.optional(),
  instrument: z.enum(INSTRUMENTS).optional(),
  tags: tags.optional(),
  score: scoreDocSchema.optional(),
  visibility: z.enum(VISIBILITIES).optional(),
  attested: z.boolean().optional(),
});

export const mineQuery = z.object({
  folderId: z.string().max(40).optional(),
  cursor: z.string().max(40).optional(),
});

export const searchQuery = z.object({
  q: z.string().trim().max(80).optional(),
  instrument: z.enum(INSTRUMENTS).optional(),
  cursor: z.string().max(40).optional(),
});

export const folderBody = z.object({
  name: z.string().trim().min(1).max(80),
  parentId: z.string().max(40).nullable().optional(),
});

export const renameFolderBody = z.object({ name: z.string().trim().min(1).max(80) });

export type SongSummary = {
  id: string;
  title: string;
  composer: string;
  instrument: (typeof INSTRUMENTS)[number];
  tags: string[];
  visibility: (typeof VISIBILITIES)[number];
  hidden: boolean;
  source: (typeof SONG_SOURCES)[number];
  bytes: number;
  /** True when the viewer owns it. */
  mine: boolean;
  updatedAt: string;
};
export type SongFull = SongSummary & { score: z.infer<typeof scoreDocSchema> };
export type SongPage = { songs: SongSummary[]; nextCursor: string | null };
export type FolderRow = { id: string; name: string; parentId: string | null; songCount: number };
