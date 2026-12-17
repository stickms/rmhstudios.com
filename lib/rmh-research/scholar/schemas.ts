/**
 * Zod schemas of the research API (`lib/rmh-research/api/research.*.server.ts`). The contracts in
 * `../scholar.contract.ts` take their query and body types from these with `import type`, so the client never loads
 * zod. Query strings arrive as strings: numbers are coerced, flags are `'1'`.
 */
import { z } from 'zod';
import { LOCALES } from '@/lib/i18n/config';
import { doiPath } from './search/candidate';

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
  /** Absent means the joined list ('all'). */
  source: z.enum(['all', 'openalex', 'crossref', 'pubmed', 'europepmc', 'arxiv', 'datacite']).optional(),
  /** Absent means any type. */
  type: z.enum(['article', 'preprint', 'book', 'dataset', 'software']).optional(),
  /** Which pass of a joined search this is (0 to 3): the page asks the next while sources are pending. */
  pass: z.coerce.number().int().min(0).max(3).optional(),
  page: page.optional(),
  from: year.optional(),
  to: year.optional(),
  oa: z.literal('1').optional(),
  sort: z.enum(['relevance', 'cited', 'newest']).optional(),
  field: fieldId.optional(),
});

const FILTER_KEY = '(?:institution|person|coauthor|venue|field|years|type|oa|sort)';

/**
 * The understood search (`/api/research/find`): every parameter of a search, with the same meaning, plus the
 * entity filters only it can apply and the switches of its interpretation.
 *
 *  - `institution`, `author`, `venue`: OpenAlex ids (`I…`, `A…`, `S…`) the reader chose from a facet, a suggestion or
 *    the candidates for a name. An id passed here is applied as given and replaces what the words said.
 *  - `type` adds `review`, which only OpenAlex can filter on.
 *  - `drop`: filters the reading set that the reader removed, comma separated (`drop=years,institution`). The words
 *    stay out of the topic and the filter is not applied.
 *  - `interpret=0`: search the words exactly as typed (identifiers still open their record).
 */
export const findQuery = searchQuery.extend({
  type: z.enum(['article', 'review', 'preprint', 'book', 'dataset', 'software']).optional(),
  institution: z
    .string()
    .trim()
    .regex(/^I\d{2,12}$/i, 'malformed id')
    .transform((s) => s.toUpperCase())
    .optional(),
  author: z
    .string()
    .trim()
    .regex(/^A\d{2,12}$/i, 'malformed id')
    .transform((s) => s.toUpperCase())
    .optional(),
  venue: z
    .string()
    .trim()
    .regex(/^S\d{2,12}$/i, 'malformed id')
    .transform((s) => s.toUpperCase())
    .optional(),
  drop: z
    .string()
    .trim()
    .max(80)
    .regex(new RegExp(`^${FILTER_KEY}(?:,${FILTER_KEY})*$`), 'unknown filter')
    .optional(),
  interpret: z.enum(['0', '1']).optional(),
});

export const idQuery = z.object({ id: address });

/** A DOI to check for notices: a bare DOI or its doi.org link, which must make a safe Crossref path (`doiPath`). */
export const doiQuery = z.object({
  doi: z
    .string()
    .trim()
    .min(6)
    .max(300)
    .refine((s) => doiPath(s) !== null, 'not a DOI'),
});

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

/**
 * A researcher's facts: an OpenAlex author id, and the language Wikidata's labels are wanted in. Only the site's own
 * languages make their own cache entry; any other tag is read as English, so a stream of language codes cannot keep
 * the facts cache cold and send each one to Wikidata.
 */
export const factsQuery = z.object({
  id: z.string().trim().regex(/^A\d{2,12}$/i, 'malformed id'),
  lang: z
    .string()
    .trim()
    .regex(/^[a-z]{2,3}(-[A-Za-z]{2,4})?$/)
    .transform((tag) => {
      const base = tag.split('-')[0]?.toLowerCase() ?? 'en';
      return (LOCALES as readonly string[]).includes(base) ? base : 'en';
    })
    .optional(),
});

export const startRIndexBody = z.object({ id: address });

/**
 * The research card's query: `id` carries an address that holds a `/` (a DOI), which the card path sends as
 * `/api/og/research/<kind>/address?id=…` so no proxy ever sees `%2F` in a path. `v` is the card version.
 */
export const ogCardQuery = z.object({
  id: z.string().trim().max(300).optional(),
  v: z.string().trim().max(40).optional(),
});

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

/**
 * The composer's count: the filters of a search without its page or order. `q` is the words (at most 300, as in a
 * search). `source` only changes the answer for `pubmed`, which counts with its own esearch; any other value reads
 * OpenAlex.
 */
export const countQuery = z.object({
  q: z.string().trim().min(1).max(300).optional(),
  field: fieldId.optional(),
  from: year.optional(),
  to: year.optional(),
  oa: z.literal('1').optional(),
  type: z.enum(['article', 'preprint', 'book', 'dataset', 'software']).optional(),
  source: z.enum(['all', 'openalex', 'crossref', 'pubmed', 'europepmc', 'arxiv', 'datacite']).optional(),
});
