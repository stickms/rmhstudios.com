import { z } from 'zod';

/** A paper page's W id and which strand of "Papers like this one" to read. */
export const neighboursQuery = z.object({
  id: z
    .string()
    .trim()
    .transform((s) => s.toUpperCase())
    .pipe(z.string().regex(/^W\d{2,12}$/, 'not an OpenAlex work id')),
  strand: z.enum(['related', 'cocited']).default('related'),
});

/** "Find later papers": the open paper's W id and its stated limitations, read in the browser. Never stored. */
export const followupsBody = z.object({
  id: z
    .string()
    .trim()
    .transform((s) => s.toUpperCase())
    .pipe(z.string().regex(/^W\d{2,12}$/, 'not an OpenAlex work id')),
  sentences: z.array(z.string().trim().min(20).max(600)).min(1).max(6),
});

/** "Find connections" in the library: an optional tag to read only those papers, and `peek=1` to compute nothing. */
export const connectionsQuery = z.object({
  tag: z.string().trim().min(1).max(40).optional(),
  peek: z.literal('1').optional(),
});
