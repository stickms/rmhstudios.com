/**
 * The contract of the understood search. Client-safe: types only. The schema is `findQuery` in `scholar/schemas.ts`,
 * the handler `api/research.find.server.ts`, the types `scholar/find/types.ts`.
 *
 * It is its own endpoint and not more fields on `/api/research/search`, for three reasons: its answer has parts a
 * search does not (what was understood, the entities, a lab, facets) and carries the search's own answer unchanged
 * inside it, so the search page keeps reading the shape it knows; a language model may stand behind it, which needs
 * its own limit and a cache policy that depends on the answer; and a page that does not ask for understanding must
 * never pay for it.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { findQuery } from './scholar/schemas';
import type { FindResponse } from './scholar/find/types';

export type {
  AppliedFilters,
  Facets,
  FacetScope,
  FilterKey,
  FilterSuggestion,
  FindIntent,
  FindReading,
  FindResponse,
  FindType,
  InstitutionCandidate,
  LabAnswer,
  LabCoauthor,
  ModelUse,
  PersonCandidate,
  ReadBy,
  Understood,
  Unmatched,
} from './scholar/find/types';

/**
 * GET /api/research/find: a search that first works out what the words are. "johns hopkins kachibatola lab" is an
 * institution and the head of a lab; "open access reviews on CRISPR since 2020" is a topic with three filters.
 * `search` inside the answer is exactly what `/api/research/search` would answer for the filters in `filters`, so
 * paging (`page`), passes (`pass`, while `search.pending` is not empty) and notices work the same way. 503 only when
 * an index the answer depended on failed and nothing could stand in.
 */
export const findApi = endpoint<{
  query: z.infer<typeof findQuery>;
  res: FindResponse;
}>()({ method: 'GET', path: '/api/research/find' });
