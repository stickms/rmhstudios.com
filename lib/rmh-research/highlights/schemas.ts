/**
 * Zod schemas of the highlights API (`../api/research.highlights*.server.ts`). The contracts in
 * `../highlights.contract.ts` take their types from these with `import type`, so the client never loads zod. Query
 * strings arrive as strings: numbers are coerced.
 */
import { z } from 'zod';
import { CITE_STYLES, type CiteStyle } from '../cite';
import { HIGHLIGHT_EXPORT_FORMATS, HIGHLIGHT_LIMITS, HIGHLIGHT_ORIGINS, HIGHLIGHT_TAGS } from '../highlights.contract';
import { isSavedWorkId, normaliseWorkId } from '../library/model';

/** A saved paper's own address (`W…` or `pmid:…`), in its stored spelling. */
const savedId = z
  .string()
  .trim()
  .refine(isSavedWorkId, 'malformed id')
  .transform(normaliseWorkId);

const page = z.number().int().min(1).max(HIGHLIGHT_LIMITS.page);
const offset = z.number().int().min(0).max(HIGHLIGHT_LIMITS.offset);
const tag = z.enum(HIGHLIGHT_TAGS);
const note = z.string().trim().max(HIGHLIGHT_LIMITS.note);
/** A highlight's id: a cuid. */
const id = z
  .string()
  .min(1)
  .max(40)
  .regex(/^[a-z0-9]+$/i, 'malformed id');

export const highlightListQuery = z.object({ work: savedId });

export const highlightCreateBody = z
  .object({
    work: savedId,
    page,
    startOffset: offset,
    endPage: page,
    endOffset: offset,
    exact: z.string().trim().min(HIGHLIGHT_LIMITS.minExact).max(HIGHLIGHT_LIMITS.exact),
    prefix: z.string().max(HIGHLIGHT_LIMITS.context).default(''),
    suffix: z.string().max(HIGHLIGHT_LIMITS.context).default(''),
    section: z.string().trim().min(1).max(HIGHLIGHT_LIMITS.section).optional(),
    origin: z.enum(HIGHLIGHT_ORIGINS),
    tag: tag.optional(),
    note: note.optional(),
  })
  .refine((b) => b.endPage > b.page || (b.endPage === b.page && b.endOffset >= b.startOffset), {
    message: 'the passage ends before it starts',
    path: ['endOffset'],
  });

export const highlightUpdateBody = z.object({ id, note: note.optional(), tag: tag.optional() });

export const highlightIdQuery = z.object({ id });

export const highlightExportQuery = z.object({
  format: z.enum(HIGHLIGHT_EXPORT_FORMATS),
  style: z.enum(CITE_STYLES as unknown as [CiteStyle, ...CiteStyle[]]).optional(),
  tag: tag.optional(),
});
