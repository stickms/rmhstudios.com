import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { pmcStatementApi } from '@/lib/rmh-pmc/posts.contract';
import { pmcStatement } from '@/lib/rmh-pmc/posts.server';

/** GET /api/rmh-pmc/posts/$slug — one live newsroom post as its page shows it. Public; 404 for any other post. */
export const route = apiRoute('/api/rmh-pmc/posts/$slug', {
  GET: implement(pmcStatementApi, { auth: 'none', rateLimit: 'read' }, async ({ params }) => {
    const statement = params.slug.length <= 200 ? await pmcStatement(params.slug) : null;
    return statement ?? Response.json({ error: 'Not found' }, { status: 404 });
  }),
});
