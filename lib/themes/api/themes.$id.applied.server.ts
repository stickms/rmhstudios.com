import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { officialThemeFor } from '@/lib/themes/official';
import { appliedThemeApi } from '@/lib/themes/themes.contract';
import { getTheme } from '@/lib/themes/themes.server';
import { deriveAppliedTheme } from '@/lib/themes/tokens';

/** GET /api/themes/:id/applied — the theme as a device caches it, derived now (draft visible to author only). */
export const route = apiRoute('/api/themes/$id/applied', {
  GET: implement(appliedThemeApi, { auth: 'optional' }, async ({ params, session }) => {
    // An official site theme's tokens are in code.
    const theme =
      officialThemeFor(params.id) ?? (await getTheme(params.id, session?.user.id ?? null));
    if (!theme) return Response.json({ error: 'Not found' }, { status: 404 });
    return Response.json(deriveAppliedTheme(params.id, theme.tokens));
  }),
});
