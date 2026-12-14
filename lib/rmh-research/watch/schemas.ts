/**
 * Zod schemas of the watches API (`../api/research.watches*.server.ts`). The contracts in `../watches.contract.ts`
 * take their types from these with `import type`, so the client never loads zod.
 */
import { z } from 'zod';

const PICKS = /^(?:T\d{1,6}|[a-z0-9-]{2,80})(?:,(?:T\d{1,6}|[a-z0-9-]{2,80})){0,2}$/;

/** Watch a set of picks: the topics page's `pick=`, one to three topic ids or keyword slugs. */
export const watchAddBody = z.object({
  pick: z.string().trim().max(260).regex(PICKS, 'up to three topic ids or keyword slugs'),
});

/** A watch by its id (a cuid). */
const watchId = z.string().trim().min(8).max(40).regex(/^[a-z0-9]+$/, 'malformed id');

export const watchUpdateBody = z.object({ id: watchId, email: z.boolean() });

export const watchItemQuery = z.object({ id: watchId });
