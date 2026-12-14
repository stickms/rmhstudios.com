import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { researcherFactsApi } from '@/lib/rmh-research/scholar.contract';
import { researcherFacts } from '@/lib/rmh-research/scholar/facts.server';
import { SourceError } from '@/lib/rmh-research/scholar/net/http.server';
import { factsQuery } from '@/lib/rmh-research/scholar/schemas';
import { sourceUnavailable } from './source-errors.server';

/**
 * GET /api/research/researcher/facts?id=&lang=: what Wikidata and ROR hold about a researcher (fields of work,
 * employers, education, awards, institution records), matched by ORCID or OpenAlex id. The language comes from
 * `lang`, never from a request header, so the answer is the same for everyone who asks it.
 */
export const route = apiRoute('/api/research/researcher/facts', {
  GET: implement(
    researcherFactsApi,
    {
      auth: 'none',
      rateLimit: 'read',
      query: factsQuery,
      cache: { visibility: 'public', maxAge: 3600, sMaxAge: 86400, staleWhileRevalidate: 604800 },
    },
    async ({ query }) => {
      try {
        return { facts: await researcherFacts(query.id, query.lang ?? 'en') };
      } catch (err) {
        if (err instanceof SourceError) return sourceUnavailable(err);
        throw err;
      }
    },
  ),
});
