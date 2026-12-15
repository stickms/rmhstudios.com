/** The query the hero and item endpoints share: a rank bracket and a window (`meta.ts`). Server endpoints only. */
import { z } from 'zod';
import { META_WINDOWS, RANK_BRACKETS } from './meta';

export const metaQuery = z.object({
  rank: z.enum(RANK_BRACKETS).optional(),
  window: z.enum(META_WINDOWS).optional(),
});
