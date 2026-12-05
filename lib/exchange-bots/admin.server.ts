/**
 * /admin/bots, RMexcHange traders section (R14): the trader settings on the bot worker's settings row, and a table of
 * every trading bot. Saves are picked up by the jobs worker on its next tick (each tick re-reads the row).
 */
import { prisma, prismaRead } from '@/lib/prisma.server';
import { logAdminAction } from '@/lib/admin-audit.server';
import { llmBudget, poolTraderCount, tradingDay, type TraderSettings } from './config';
import { prismaTraderRepo } from './repo.server';

export interface TraderBotRow {
  botId: string;
  name: string | null;
  handle: string | null;
  tier: string;
  liquidity: boolean;
  poster: boolean;
  persona: boolean;
  strategyKind: string | null;
  /** Last equity read, a decimal string; null before the bot first traded. */
  equity: string | null;
  /** Season P&L against the 100,000.00 start, a decimal string. */
  pnl: string | null;
  ordersToday: number;
  strategyAt: string | null;
}

export interface TraderAdminData {
  settings: TraderSettings;
  /** Bots the roster will hold at these settings (pool share + personas). */
  plannedTraders: number;
  poolSize: number;
  llmBudget: number;
  llmCallsToday: number;
  traders: TraderBotRow[];
}

export const STARTING_EQUITY = 100_000;

export async function getTraderAdmin(now = Date.now()): Promise<TraderAdminData> {
  const day = tradingDay(now);
  const [settings, poolSize, rows, llmCallsToday] = await Promise.all([
    prismaTraderRepo.loadSettings(),
    prismaRead.user.count({ where: { isBot: true } }),
    // bounded: one row per trading bot, at most the bot pool (capped at 1000) plus 20 personas.
    prismaRead.exchangeBotTrader.findMany({
      orderBy: { createdAt: 'asc' },
      select: {
        botId: true,
        tier: true,
        liquidity: true,
        poster: true,
        persona: true,
        strategyKind: true,
        equity: true,
        ordersDay: true,
        ordersToday: true,
        strategyAt: true,
        bot: { select: { name: true, handle: true } },
      },
    }),
    prismaTraderRepo.llmCallsToday(day),
  ]);
  const personas = rows.filter((r) => r.persona).length;
  const plannedTraders = poolTraderCount(settings, Math.max(0, poolSize - personas)) + settings.personas;
  return {
    settings,
    plannedTraders,
    poolSize,
    llmBudget: llmBudget(settings, plannedTraders),
    llmCallsToday,
    traders: rows.map((r) => ({
      botId: r.botId,
      name: r.bot.name,
      handle: r.bot.handle,
      tier: r.tier,
      liquidity: r.liquidity,
      poster: r.poster,
      persona: r.persona,
      strategyKind: r.strategyKind,
      equity: r.equity,
      pnl: r.equity === null ? null : (Number(r.equity) - STARTING_EQUITY).toFixed(2),
      ordersToday: r.ordersDay === day ? r.ordersToday : 0,
      strategyAt: r.strategyAt?.toISOString() ?? null,
    })),
  };
}

export async function saveTraderSettings(adminId: string, s: TraderSettings): Promise<TraderAdminData> {
  const data = {
    tradersEnabled: s.enabled,
    traderSharePct: s.sharePct,
    traderPersonas: s.personas,
    traderPosters: s.posters,
    traderTierSloppyPct: s.tierSloppyPct,
    traderTierAveragePct: s.tierAveragePct,
    traderTierSkilledPct: s.tierSkilledPct,
    traderBotOrdersPerMin: s.botOrdersPerMin,
    traderMaxOpenOrders: s.maxOpenOrders,
    traderMaxPositionPct: s.maxPositionPct,
    traderGlobalOrdersPerMin: s.globalOrdersPerMin,
    traderLlmCallsPerDay: s.llmCallsPerDay,
  };
  await prisma.botWorkerSettings.upsert({
    where: { id: 'default' },
    create: { id: 'default', ...data, updatedById: adminId },
    update: { ...data, updatedById: adminId },
  });
  await logAdminAction(adminId, 'bot-traders.update', {
    targetType: 'bot_worker_settings',
    targetId: 'default',
    detail: JSON.stringify(s),
  });
  return getTraderAdmin();
}
