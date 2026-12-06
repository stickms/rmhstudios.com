/**
 * The party journal endpoints (RMHCharacters, sprint 17 feature 02). Client-safe: types only.
 *
 * Every read is for the party's current members (404 for anyone else, whatever the reason); every write is for its game
 * master alone. A taken-down entry is absent for the players and reads `removed` for the game master.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { createEntryBody, journalListQuery, updateEntryBody } from './journal-schema';

export interface JournalEntry {
  id: string;
  /** Member text: render with `dir="auto"`. Empty on a removed entry. */
  title: string;
  /** Plain text with paragraphs; never made into links. Empty on a removed entry. */
  body: string;
  /** The game master's day, `YYYY-MM-DD`, or null. */
  sessionOn: string | null;
  pinned: boolean;
  createdAt: number;
  updatedAt: number;
  /** True for a taken-down entry, which only the game master is told about; its title and body are empty. */
  removed: boolean;
}

export interface JournalList {
  /** The pinned entry, on the first page only (it is never repeated in `entries`). */
  pinned: JournalEntry | null;
  /** Newest session first. */
  entries: JournalEntry[];
  /** Pass as `after` for the next page; null when there is none. */
  next: string | null;
  /** Whether the viewer is the game master and so may write. */
  canWrite: boolean;
}

export const listJournalApi = endpoint<{
  query: z.infer<typeof journalListQuery>;
  res: JournalList;
}>()({ method: 'GET', path: '/api/rmhcharacters/parties/$id/journal' });

export const createJournalEntryApi = endpoint<{
  body: z.infer<typeof createEntryBody>;
  res: { entry: JournalEntry };
}>()({ method: 'POST', path: '/api/rmhcharacters/parties/$id/journal' });

export const updateJournalEntryApi = endpoint<{
  body: z.infer<typeof updateEntryBody>;
  res: { entry: JournalEntry };
}>()({ method: 'PATCH', path: '/api/rmhcharacters/parties/$id/journal/$entryId' });

export const deleteJournalEntryApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/rmhcharacters/parties/$id/journal/$entryId',
});
