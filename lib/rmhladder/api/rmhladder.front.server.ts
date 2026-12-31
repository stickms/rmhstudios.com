import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { ladderFrontApi } from '@/lib/rmhladder/jobs.contract';
import { readFrontLedger } from '@/lib/rmhladder/server/jobs.server';

export const route = apiRoute('/api/rmhladder/front', {
  GET: implement(ladderFrontApi, { auth: 'optional', rateLimit: 'read' }, async ({ userId }) => {
    // As the route's server function: a database that cannot answer costs the board's rows, not the page.
    try {
      return Response.json(await readFrontLedger(userId));
    } catch {
      return Response.json(null);
    }
  }),
});
