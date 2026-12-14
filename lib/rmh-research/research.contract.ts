/**
 * Contracts for RMH Research. The microsite's data is a checked-in catalogue
 * read directly by its pages, so the only endpoint is its link-preview card.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { ogCardQuery } from './scholar/schemas';

/** The kinds of research page that have a card of their own. */
export const RESEARCH_CARD_KINDS = ['paper', 'author', 'field'] as const;
export type ResearchCardKind = (typeof RESEARCH_CARD_KINDS)[number];

/**
 * The Open Graph card for a paper, an author or a field: a 1200x630 PNG named
 * in the page's `og:image` (`researchCardPath`). An id holding a `/` (a DOI)
 * travels in the query: `$id` is then `address` and the id is `?id=`.
 */
export const researchOgCardApi = endpoint<{
  query: z.infer<typeof ogCardQuery>;
  res: never;
}>()({ method: 'GET', path: '/api/og/research/$kind/$id' });
