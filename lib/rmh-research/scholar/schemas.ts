/**
 * Zod schemas of the research API (`lib/rmh-research/api/research.*.server.ts`). The contracts in
 * `../scholar.contract.ts` take their query and body types from these with `import type`, so the client never loads
 * zod. Query strings arrive as strings: numbers are coerced, flags are `'1'`.
 */
import { z } from 'zod';

const year = z.coerce.number().int().min(1500).max(2100);
const page = z.coerce.number().int().min(1).max(50);
/** An OpenAlex field id (`fields.ts`). */
const fieldId = z.coerce.number().int().min(11).max(36);
/** Any address the site reads a paper or researcher by: `W…`, `A…`, `doi:…`, `pmid:…`, `orcid:…` and so on. */
const address = z
  .string()
  .trim()
  .min(2)
  .max(200)
  .refine((s) => !/[\s<>"]/.test(s), 'malformed id');

export const searchQuery = z.object({
  q: z.string().trim().min(1).max(300),
  kind: z.enum(['works', 'authors']).optional(),
  source: z.enum(['openalex', 'pubmed']).optional(),
  page: page.optional(),
  from: year.optional(),
  to: year.optional(),
  oa: z.literal('1').optional(),
  sort: z.enum(['relevance', 'cited', 'newest']).optional(),
  field: fieldId.optional(),
});

export const idQuery = z.object({ id: address });

export const citationsQuery = z.object({
  id: address,
  dir: z.enum(['cited-by', 'references']),
  page: page.optional(),
});

export const researcherWorksQuery = z.object({
  id: address,
  page: page.optional(),
  sort: z.enum(['cited', 'newest']).optional(),
});

export const fieldQuery = z.object({ slug: z.string().trim().min(2).max(60) });

export const registerQuery = z.object({
  field: fieldId.optional(),
  page: page.optional(),
});

export const suggestQuery = z.object({ q: z.string().trim().min(1).max(80) });

export const startRIndexBody = z.object({ id: address });

/**
 * A paper whose open-access PDF the site may fetch and serve: an OpenAlex work id or a PubMed id, the two addresses
 * a work page is known by. Nothing else, so the PDF routes cannot be pointed at a URL.
 */
const pdfId = z
  .string()
  .trim()
  .regex(/^(?:W\d{2,12}|pmid:\d{1,9})$/i, 'malformed id');

export const pdfQuery = z.object({ id: pdfId });

export const pdfPrepareBody = z.object({ id: pdfId });
