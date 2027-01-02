/**
 * RMHbox — Sequence Sam Zod schemas: the client-to-server tap and the settings.
 * Server-side only; the client sends `{ pad }` through emitGameInput.
 */

import { z } from 'zod';
import { SS_PAD_COUNT } from './sequence';

/** A tap on one of the four pads. */
export const TapInputSchema = z.object({
  type: z.literal('tap').optional(),
  pad: z
    .number()
    .int()
    .min(0)
    .max(SS_PAD_COUNT - 1),
});
