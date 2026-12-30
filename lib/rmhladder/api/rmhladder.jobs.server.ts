import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { ladderJobsApi } from '@/lib/rmhladder/jobs.contract';
import { fetchJobsSchema } from '@/lib/rmhladder/server-fn-schemas.server';
import { readJobs } from '@/lib/rmhladder/server/jobs.server';

const query = z.object({
  preset: z.string().optional(),
  q: z.string().optional(),
  cities: z.string().optional(),
  programTypes: z.string().optional(),
  sort: z.string().optional(),
  minPay: z.string().optional(),
  pages: z.string().optional(),
});

const list = (text: string | undefined): unknown => {
  if (text === undefined) return undefined;
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
};

export const route = apiRoute('/api/rmhladder/jobs', {
  GET: implement(
    ladderJobsApi,
    { auth: 'optional', rateLimit: 'read', query },
    async ({ userId, query: asked }) => {
      // The same schema the route's server function parses with.
      const filters = fetchJobsSchema.safeParse({
        preset: asked.preset,
        q: asked.q,
        cities: list(asked.cities),
        programTypes: list(asked.programTypes),
        sort: asked.sort,
        minPay: asked.minPay === undefined ? undefined : Number(asked.minPay),
      });
      const pages = z.coerce.number().int().min(1).max(100).safeParse(asked.pages ?? 1);
      if (!filters.success || !pages.success) {
        return Response.json({ error: 'Invalid filters' }, { status: 400 });
      }
      // "Load more" draws every page asked for again: the query layer ranks the whole list each time anyway.
      const result = await readJobs(userId, { ...filters.data, take: 50 * pages.data });
      return Response.json({ ...result, isAuthenticated: Boolean(userId) });
    },
  ),
});
