import { apiRoute } from '@/lib/api/route.server';
import { z } from 'zod';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/admin/admin-ops.contract';
import { getTraderAdmin, saveTraderSettings } from '@/lib/exchange-bots/admin.server';
import { TRADER_SETTINGS_BOUNDS as B } from '@/lib/exchange-bots/config';

const bounded = (k: keyof typeof B) => z.number().int().min(B[k].min).max(B[k].max);

const settingsSchema = z
  .object({
    enabled: z.boolean(),
    sharePct: bounded('sharePct'),
    personas: bounded('personas'),
    posters: bounded('posters'),
    tierSloppyPct: bounded('tierSloppyPct'),
    tierAveragePct: bounded('tierAveragePct'),
    tierSkilledPct: bounded('tierSkilledPct'),
    botOrdersPerMin: bounded('botOrdersPerMin'),
    maxOpenOrders: bounded('maxOpenOrders'),
    maxPositionPct: bounded('maxPositionPct'),
    globalOrdersPerMin: bounded('globalOrdersPerMin'),
    llmCallsPerDay: bounded('llmCallsPerDay'),
  })
  .refine((s) => s.tierSloppyPct + s.tierAveragePct + s.tierSkilledPct === 100, {
    message: 'The tier mix must add up to 100.',
  });

/**
 * GET /api/admin/bots/traders — RMexcHange trader-bot settings and every trading bot.
 * PUT /api/admin/bots/traders — save them (the kill switch included); the jobs worker picks them up on its next tick.
 */
export const route = apiRoute('/api/admin/bots/traders', {
  GET: implement(C.getAdminBotTradersApi, { auth: 'admin', rateLimit: 'read' }, async () =>
    Response.json(await getTraderAdmin()),
  ),
  PUT: implement(
    C.saveAdminBotTradersApi,
    { auth: 'admin', rateLimit: 'write', body: settingsSchema },
    async ({ userId, body }) => Response.json(await saveTraderSettings(userId, body)),
  ),
});
