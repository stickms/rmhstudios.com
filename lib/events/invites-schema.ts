/** Request schemas for the invite endpoints (zod; the contracts import their types only). */
import { z } from 'zod';

export const inviteBody = z.object({ userId: z.string().min(1).max(64) });

export const uninviteQuery = z.object({ userId: z.string().min(1).max(64) });

export const declineQuery = z.object({ eventId: z.string().min(1).max(64) });
