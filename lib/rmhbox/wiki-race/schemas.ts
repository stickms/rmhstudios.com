/**
 * Wiki-Race — Zod Validation Schemas
 *
 * Input validation for navigation and back-navigation actions.
 */

import { z } from 'zod';

/** Schema for navigating to a new article via a wiki link. */
export const NavigateSchema = z.object({
  targetTitle: z
    .string()
    .min(1)
    .max(300)
    .transform((s) => s.trim()),
});

/** Schema for navigating back to a previous article in the path. */
export const GoBackSchema = z.object({
  targetTitle: z.string().min(1).max(300),
  pathIndex: z.number().int().min(0),
});
