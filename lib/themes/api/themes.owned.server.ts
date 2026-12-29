import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { ownedThemesApi } from '@/lib/themes/themes.contract';
import { listOwnedThemes } from '@/lib/themes/themes.server';

/** GET /api/themes/owned — what `fetchOwnedThemes` gives the React settings pages. */
export const route = apiRoute('/api/themes/owned', {
  GET: implement(ownedThemesApi, {}, async ({ session }) =>
    Response.json({ themes: await listOwnedThemes(session.user.id) }),
  ),
});
