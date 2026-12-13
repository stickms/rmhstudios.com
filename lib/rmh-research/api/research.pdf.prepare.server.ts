import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { preparePdfApi, type PreparePdfResponse } from '@/lib/rmh-research/pdf.contract';
import { chargePdfFetch, ensurePdf, pdfFetchNeeded } from '@/lib/rmh-research/scholar/pdf.server';
import { pdfPrepareBody } from '@/lib/rmh-research/scholar/schemas';

/**
 * Calls of the prepare route. A paper already stored, or one with no copy the site may keep, is answered without
 * asking any host, so the wrapper only stops a runaway client; a paper that will be fetched is charged to the fetch
 * budget (`chargePdfFetch`) as well.
 */
const PREPARE_LIMIT = { policy: 'read', limit: 120, windowMs: 60_000, prefix: 'research-pdf-prepare' } as const;

/**
 * POST /api/research/pdf/prepare: fetch a paper's open-access PDF into storage, or find the copy already there, and
 * say whether the reader can open it. Open to visitors without an account (reading open-access papers is free; only
 * the AI and email features need one), so the limits are per address, and the fetch budget is shared with the file
 * route's fetch path. The answer depends on what this server has stored and fetched, so nothing may cache it.
 */
export const route = apiRoute('/api/research/pdf/prepare', {
  POST: implement(
    preparePdfApi,
    { auth: 'none', rateLimit: PREPARE_LIMIT, body: pdfPrepareBody },
    async ({ request, body }) => {
      if (await pdfFetchNeeded(body.id)) {
        const limited = await chargePdfFetch(request);
        if (limited) return limited;
      }
      const made = await ensurePdf(body.id);
      const answer: PreparePdfResponse = made.ok
        ? { ready: true, bytes: made.bytes, host: made.host }
        : { ready: false, reason: made.reason, landingUrl: made.landingUrl, hostUrl: made.hostUrl };
      return Response.json(answer, { headers: { 'Cache-Control': 'no-store' } });
    },
  ),
});
