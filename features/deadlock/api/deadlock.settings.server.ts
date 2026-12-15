import { z } from 'zod';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { deadlockSettingsApi } from '@features/deadlock/engine/deadlock.contract';
import { saveImpactWeights } from '@features/deadlock/engine/admin.server';
import { MAX_MODE_WEIGHT } from '@features/deadlock/engine/impact';

const weight = z.number().min(0).max(MAX_MODE_WEIGHT);
const body = z.object({ weights: z.object({ ranked: weight, unranked: weight, brawl: weight }) });

/** PUT /api/deadlock/settings: an admin sets how much ranked, unranked and Street Brawl games count toward impact. */
export const route = apiRoute('/api/deadlock/settings', {
  PUT: implement(deadlockSettingsApi, { auth: 'admin', rateLimit: 'write', body }, async ({ body: b, userId }) => ({
    ok: true as const,
    weights: await saveImpactWeights(b.weights, userId),
  })),
});
