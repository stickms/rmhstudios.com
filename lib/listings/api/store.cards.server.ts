import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getStoreCardsApi } from '@/lib/listings/store.contract';
import { storeCardGroups } from '@/lib/listings/card.server';

/** GET /api/store/cards: the Store's Cards tab (the React loader reads the same function). */
export const route = apiRoute('/api/store/cards', {
  GET: implement(getStoreCardsApi, { auth: 'optional' }, async ({ session }) =>
    Response.json({ groups: await storeCardGroups(session?.user.id ?? null) }),
  ),
});
