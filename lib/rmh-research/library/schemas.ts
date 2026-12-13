/**
 * Zod schemas of the saved-library API (`../api/research.library*.server.ts`). The contracts in
 * `../library.contract.ts` take their types from these with `import type`, so the client never loads zod. Query
 * strings arrive as strings: numbers are coerced.
 */
import { z } from 'zod';
import { CITE_FORMATS } from '../cite';
import { LIBRARY_LIMITS, LIBRARY_SORTS, READ_STATUSES } from '../library.contract';
import { dedupeTags, isSavedWorkId, normaliseTag, normaliseWorkId, parseIdList } from './model';

/** Any address a paper is known by; saving resolves it through the sources (`scholar/schemas.ts` takes the same). */
const anyAddress = z
  .string()
  .trim()
  .min(2)
  .max(200)
  .refine((s) => !/[\s<>"]/.test(s), 'malformed id');

/** A saved paper's own address (`W…` or `pmid:…`), in its stored spelling. */
const savedId = z
  .string()
  .trim()
  .refine(isSavedWorkId, 'malformed id')
  .transform(normaliseWorkId);

/** One tag: tidied first, then held to 1 to 40 characters with no control characters. */
const tag = z
  .string()
  .max(200)
  .transform(normaliseTag)
  .pipe(
    z
      .string()
      .min(1)
      .max(LIBRARY_LIMITS.tagLength)
      // eslint-disable-next-line no-control-regex -- control characters are exactly what this refuses
      .refine((s) => !/[\u0000-\u001f\u007f]/.test(s), 'malformed tag'),
  );

const status = z.enum(READ_STATUSES);
/** An OpenAlex field id (`scholar/fields.ts`). */
const fieldId = z.coerce.number().int().min(11).max(36);

export const libraryListQuery = z.object({
  q: z.string().trim().min(1).max(200).optional(),
  tag: tag.optional(),
  status: status.optional(),
  field: fieldId.optional(),
  sort: z.enum(LIBRARY_SORTS).optional(),
  cursor: z.string().min(1).max(4000).optional(),
  limit: z.coerce.number().int().min(1).max(LIBRARY_LIMITS.pageSizeMax).optional(),
});

export const librarySaveBody = z.object({ id: anyAddress });

export const libraryItemQuery = z.object({ id: savedId });

export const libraryUpdateBody = z.object({
  id: savedId,
  tags: z.array(tag).max(LIBRARY_LIMITS.tags).transform(dedupeTags).optional(),
  note: z.string().trim().max(LIBRARY_LIMITS.note).optional(),
  status: status.optional(),
  /** Null clears it. */
  lastPage: z.number().int().min(1).max(LIBRARY_LIMITS.lastPage).nullable().optional(),
});

export const libraryExportQuery = z.object({
  format: z.enum(CITE_FORMATS),
  tag: tag.optional(),
  status: status.optional(),
  /** A comma list of saved-paper addresses, at most `LIBRARY_LIMITS.exportIds`. */
  ids: z
    .string()
    .max(LIBRARY_LIMITS.exportIds * 16)
    .refine((s) => parseIdList(s) !== null, 'malformed id list')
    .optional(),
});
