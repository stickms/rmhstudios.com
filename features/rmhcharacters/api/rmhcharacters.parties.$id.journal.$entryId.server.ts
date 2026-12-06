import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { restrictionResponse } from '@/lib/moderation/restrictions.server';
import { deleteJournalEntryApi, updateJournalEntryApi } from '@features/rmhcharacters/engine/journal.contract';
import { journalEntryParams, updateEntryBody } from '@features/rmhcharacters/engine/journal-schema';
import { deleteJournalEntry, journalRefusal, updateJournalEntry } from '@features/rmhcharacters/engine/journal.server';

const NO_STORE = { 'Cache-Control': 'private, no-store' };

/**
 * /api/rmhcharacters/parties/$id/journal/$entryId — edit or delete one entry. The game master only; a player gets 403
 * and anyone not in the party a 404. Editing is refused while the game master is under a `comment` timeout, and never
 * notifies the party. A removed entry cannot be edited, but can be deleted.
 */
export const route = apiRoute('/api/rmhcharacters/parties/$id/journal/$entryId', {
  PATCH: implement(
    updateJournalEntryApi,
    { rateLimit: 'write', body: updateEntryBody },
    async ({ userId, params, body }) => {
      const p = journalEntryParams.safeParse(params);
      if (!p.success) return journalRefusal('NOT_FOUND');
      const restricted = await restrictionResponse(userId, 'comment');
      if (restricted) return restricted;
      const done = await updateJournalEntry(userId, p.data.id, p.data.entryId, body);
      return done.ok ? Response.json({ entry: done.value }, { headers: NO_STORE }) : journalRefusal(done.code);
    },
  ),
  DELETE: implement(deleteJournalEntryApi, { rateLimit: 'write' }, async ({ userId, params }) => {
    const p = journalEntryParams.safeParse(params);
    if (!p.success) return journalRefusal('NOT_FOUND');
    const done = await deleteJournalEntry(userId, p.data.id, p.data.entryId);
    return done.ok ? Response.json({ ok: true }, { headers: NO_STORE }) : journalRefusal(done.code);
  }),
});
