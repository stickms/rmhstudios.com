/** Zod schemas for the party journal endpoints. Server-side by use; the contract and the UI import types only. */
import { z } from 'zod';
import {
  cleanBody,
  cleanTitle,
  isSessionDay,
  JOURNAL_BODY_MAX,
  JOURNAL_CURSOR_PATTERN,
  JOURNAL_TITLE_MAX,
} from './journal';

const idParam = z.string().min(1).max(100);

export const journalParams = z.object({ id: idParam });
export const journalEntryParams = z.object({ id: idParam, entryId: idParam });

/** The raw text is bounded before it is cleaned, so a huge body is refused without being scanned. */
const title = z
  .string()
  .max(JOURNAL_TITLE_MAX * 4)
  .transform(cleanTitle)
  .pipe(z.string().min(1).max(JOURNAL_TITLE_MAX));
const body = z
  .string()
  .max(JOURNAL_BODY_MAX * 2)
  .transform(cleanBody)
  .pipe(z.string().min(1).max(JOURNAL_BODY_MAX));
const sessionOn = z.string().refine(isSessionDay);

export const journalListQuery = z.object({ after: z.string().regex(JOURNAL_CURSOR_PATTERN).optional() });

export const createEntryBody = z.object({
  title,
  body,
  sessionOn: sessionOn.nullable().optional(),
  pinned: z.boolean().optional(),
});

/** Any of the fields; `sessionOn: null` clears the day. At least one must be sent. */
export const updateEntryBody = z
  .object({
    title: title.optional(),
    body: body.optional(),
    sessionOn: sessionOn.nullable().optional(),
    pinned: z.boolean().optional(),
  })
  .refine((v) => Object.values(v).some((x) => x !== undefined));
