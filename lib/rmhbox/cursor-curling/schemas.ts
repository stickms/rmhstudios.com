/**
 * RMHbox — Cursor Curling Zod schemas: the two client-to-server inputs and the settings.
 *
 * A throw is an angle and a power and nothing else (`.strict()`: a payload that also names a position is refused, not
 * trimmed). A sweep stroke carries the pointer's position on the rink, never a stone's.
 */

import { z } from 'zod';
import { CU_HEIGHT, CU_WIDTH } from './physics';
import { CC_MAX_AIM_SECONDS, CC_MAX_ENDS, CC_MIN_AIM_SECONDS, CC_MIN_ENDS } from './settings';

export { CC_ACTION_SWEEP, CC_ACTION_THROW, CC_RATE_LIMIT_KEYS } from './settings';

/** Radians from straight up, positive to the right (the handler clamps it to 30 degrees); power 0..1. */
export const ThrowStoneSchema = z
  .object({
    angle: z
      .number()
      .finite()
      .min(-Math.PI / 2)
      .max(Math.PI / 2),
    power: z.number().finite().min(0).max(1),
  })
  .strict();
export type ThrowStoneInput = z.infer<typeof ThrowStoneSchema>;

/** One pointer movement over the ice. */
export const SweepSchema = z
  .object({
    x: z.number().finite().min(0).max(CU_WIDTH),
    y: z.number().finite().min(0).max(CU_HEIGHT),
  })
  .strict();
export type SweepInput = z.infer<typeof SweepSchema>;

/** The host's settings as the handler reads them (the lobby has already clamped them). */
export const CursorCurlingSettingsSchema = z.object({
  ends: z.number().int().min(CC_MIN_ENDS).max(CC_MAX_ENDS),
  aimSeconds: z.number().int().min(CC_MIN_AIM_SECONDS).max(CC_MAX_AIM_SECONDS),
});
export type CursorCurlingSettings = z.infer<typeof CursorCurlingSettingsSchema>;
