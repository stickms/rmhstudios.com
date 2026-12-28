import { implement } from '@/lib/api/implement.server';
import { apiRoute } from '@/lib/api/route.server';
import { fontHeadLinks, PREPAINT_FONTS } from '@/lib/appearance/font-head';
import { DEFAULT_FONTS, type FontSlot } from '@/lib/appearance/fonts';
import { resolveRequestFonts } from '@/lib/appearance/fonts-request';
import { isSelfExcluded } from '@/lib/economy/play-limits.server';
import { orFallback, withTimeout } from '@/lib/errors/settle';
import { buildPrepaintConfig, serializePrepaintConfig } from '@/lib/prepaint/config';
import { viewerApi } from '@/lib/session/viewer.contract';
import { loadViewer } from '@/lib/session/viewer.server';

const SLOTS: readonly FontSlot[] = ['main', 'reading', 'mono'];

/**
 * GET /api/viewer — who the caller is and what they chose, as the head and the shell of a page need it. The Rust web
 * server asks on each page it draws for a reader with a session or fonts of their own. It says only what the caller's
 * own pages already carry.
 */
export const route = apiRoute('/api/viewer', {
  GET: implement(viewerApi, { auth: 'optional' }, async ({ request, session }) => {
    const cookie = request.headers.get('cookie');
    const [viewer, riskHidden] = await Promise.all([
      loadViewer(session?.user, cookie),
      // A failed or slow lookup hides nothing, as in the browser (hooks/useRiskSurfacesHidden.ts).
      session?.user
        ? withTimeout(orFallback(isSelfExcluded(session.user.id), false, { source: 'viewer:self-exclusion' }), 400, false)
        : false,
    ]);
    const { choice } = resolveRequestFonts({ row: viewer.accountFonts, cookieHeader: cookie });
    const links = fontHeadLinks(choice);
    return {
      user: viewer.user,
      layout: viewer.layoutSeed,
      riskHidden,
      prepaint: serializePrepaintConfig(buildPrepaintConfig({ seed: viewer.appearanceSeed, fonts: PREPAINT_FONTS })),
      fonts: {
        chosen: Object.fromEntries(
          SLOTS.filter((slot) => choice[slot] !== DEFAULT_FONTS[slot]).map((slot) => [slot, choice[slot]]),
        ),
        preloads: links.preloads.map((link) => link.href),
        sheets: links.sheets.map((link) => link.href),
      },
    };
  }),
});
