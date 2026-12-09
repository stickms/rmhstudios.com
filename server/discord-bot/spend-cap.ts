/**
 * The bot's optional daily ceiling on DeepSeek spend (`DISCORD_BOT_AI_DAILY_USD`).
 *
 * Every model call the bot makes is metered into the `AiUsage` ledger as `discord-bot`
 * (`meteredAiFetch`), but metering only records. With the variable set, `DeepSeekClient` asks this
 * gate before each call and refuses once the day's (UTC) recorded spend reaches the ceiling, so no
 * amount of /chat, mentions or proactive posts can run the shared DeepSeek balance down past it.
 * Every caller already degrades on a refusal (a fixed /chat line, the mention fallback, a template).
 *
 * Unset or blank: no ceiling (the behaviour before it existed). Set but not a non-negative number:
 * closed, a typo about money is not "unlimited". A ledger read that fails also refuses (fail closed).
 * The day's sum is cached for a minute, so a burst may pass the ceiling by about a minute of spend.
 */
import { num, type Sql } from './db';
import type { SpendGate } from './deepseek';

export const DAILY_CAP_ENV = 'DISCORD_BOT_AI_DAILY_USD';
/** The `AiUsage.task` the bot's DeepSeek client meters under (`meteredAiFetch('discord-bot')`). */
export const BOT_LEDGER_TASK = 'discord-bot';
const SUM_CACHE_MS = 60_000;

interface GateLogger {
  warn(fields: Record<string, unknown>): void;
}

/** The ceiling in micro-dollars: null for none, 0 (closed) for a value that is not a non-negative number. */
export function dailyCapMicros(
  env: Record<string, string | undefined> = process.env,
  logger: GateLogger | null = null,
): number | null {
  const raw = env[DAILY_CAP_ENV]?.trim();
  if (!raw) return null;
  const usd = Number(raw);
  if (!Number.isFinite(usd) || usd < 0) {
    logger?.warn({
      event: 'discord_bot.ai_daily_cap_invalid',
      message: `${DAILY_CAP_ENV} is not a non-negative number; bot AI calls are refused until it is fixed`,
    });
    return 0;
  }
  return Math.round(usd * 1_000_000);
}

/** Midnight UTC of the day holding `nowMs`. */
export function utcDayStart(nowMs: number): Date {
  const d = new Date(nowMs);
  return new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate()));
}

export class DailySpendGate implements SpendGate {
  private cached: { day: number; micros: number; at: number } | null = null;

  constructor(
    private readonly sql: Sql,
    private readonly capMicros: number | null,
    private readonly logger: GateLogger | null = null,
    private readonly now: () => number = Date.now,
  ) {}

  async allow(): Promise<boolean> {
    if (this.capMicros === null) return true;
    if (this.capMicros <= 0) return false;
    const now = this.now();
    const day = utcDayStart(now).getTime();
    const c = this.cached;
    if (!c || c.day !== day || now - c.at >= SUM_CACHE_MS) {
      try {
        const row = await this.sql.one<{ micros: unknown }>(
          `SELECT COALESCE(SUM("costMicros"), 0) AS "micros" FROM "ai_usage" WHERE "task" = $1 AND "createdAt" >= $2`,
          BOT_LEDGER_TASK,
          new Date(day),
        );
        this.cached = { day, micros: num(row?.micros), at: now };
      } catch (err) {
        this.logger?.warn({
          event: 'discord_bot.ai_daily_cap_read_failed',
          err: (err as Error).message,
        });
        return false;
      }
    }
    const spent = this.cached!.micros;
    if (spent >= this.capMicros) {
      this.logger?.warn({ event: 'discord_bot.ai_daily_cap_reached', spentMicros: spent, capMicros: this.capMicros });
      return false;
    }
    return true;
  }
}
