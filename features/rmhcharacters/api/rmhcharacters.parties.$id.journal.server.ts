import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { restrictionResponse } from '@/lib/moderation/restrictions.server';
import { createJournalEntryApi, listJournalApi } from '@features/rmhcharacters/engine/journal.contract';
import { createEntryBody, journalListQuery, journalParams } from '@features/rmhcharacters/engine/journal-schema';
import { createJournalEntry, journalRefusal, listJournal } from '@features/rmhcharacters/engine/journal.server';

const NO_STORE = { 'Cache-Control': 'private, no-store' };

/**
 * /api/rmhcharacters/parties/$id/journal — a party's session journal.
 *
 * GET answers a page of entries (the pinned one leads the first page) to the party's current members; anyone else,
 * a removed player included, gets the same 404. POST writes an entry: the game master only, refused while they are
 * under a `comment` timeout, 500 entries a party. Private: never cached.
 */
export const route = apiRoute('/api/rmhcharacters/parties/$id/journal', {
  GET: implement(listJournalApi, { rateLimit: 'read', query: journalListQuery }, async ({ userId, params, query }) => {
    const p = journalParams.safeParse(params);
    if (!p.success) return journalRefusal('NOT_FOUND');
    const list = await listJournal(userId, p.data.id, query.after);
    return list ? Response.json(list, { headers: NO_STORE }) : journalRefusal('NOT_FOUND');
  }),
  POST: implement(
    createJournalEntryApi,
    { rateLimit: 'write', body: createEntryBody },
    async ({ userId, params, body }) => {
      const p = journalParams.safeParse(params);
      if (!p.success) return journalRefusal('NOT_FOUND');
      const restricted = await restrictionResponse(userId, 'comment');
      if (restricted) return restricted;
      const made = await createJournalEntry(userId, p.data.id, body);
      return made.ok
        ? Response.json({ entry: made.value }, { status: 201, headers: NO_STORE })
        : journalRefusal(made.code);
    },
  ),
});
