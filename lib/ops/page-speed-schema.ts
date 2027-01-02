import { z } from 'zod';
import { SPEED_DAYS, SPEED_DEVICES } from './page-speed';

export const pageSpeedQuery = z.object({
  /** UTC days to read, today included. */
  days: z.enum(SPEED_DAYS).default('7'),
  device: z.enum(SPEED_DEVICES).default('all'),
});
