import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { refusalBody } from '@/lib/errors/codes';
import { enqueueRIndex } from '@/lib/rmh-research/r-index-jobs.server';
import { rIndexApi, startRIndexApi } from '@/lib/rmh-research/scholar.contract';
import { readRIndex, startRIndex } from '@/lib/rmh-research/scholar/r-index-store.server';
import { idQuery, startRIndexBody } from '@/lib/rmh-research/scholar/schemas';

/** Six new measurements per visitor per ten minutes: each one is up to several hundred OpenAlex requests. */
const START_LIMIT = { policy: 'write', limit: 6, windowMs: 10 * 60_000, prefix: 'research-r-index' } as const;

/**
 * /api/research/r-index. GET reads a researcher's stored r-index, finished or in progress (the page polls it while
 * a run goes, so it is never cached). POST starts a measurement on the job queue, or joins the one already running.
 * Open to visitors without an account: the number is public data about public papers.
 */
export const route = apiRoute('/api/research/r-index', {
  GET: implement(rIndexApi, { auth: 'none', rateLimit: 'read', query: idQuery }, async ({ query }) => {
    const state = await readRIndex(query.id);
    return Response.json({ state }, { headers: { 'Cache-Control': 'no-store' } });
  }),
  POST: implement(
    startRIndexApi,
    { auth: 'optional', rateLimit: START_LIMIT, body: startRIndexBody },
    async ({ body }) => {
      const now = new Date();
      const res = await startRIndex(body.id, now, (authorId) => enqueueRIndex(authorId, now.getUTCFullYear()));
      if (res.ok) return { state: res.state, started: res.started };
      if (res.reason === 'busy') return Response.json({ ...refusalBody('RATE_LIMITED') }, { status: 429 });
      return Response.json({ error: 'Not found' }, { status: 404 });
    },
  ),
});
