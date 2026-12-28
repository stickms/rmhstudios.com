/**
 * RMexcHange trader bots: the admin settings, their bounds and defaults, and the pure roster rules (who trades, which
 * skill tier, who must provide liquidity, who posts) (R14). No database; client-safe, so /admin/bots validates with the
 * same bounds.
 */

export const TIERS = ['sloppy', 'average', 'skilled'] as const;
export type Tier = (typeof TIERS)[number];

export interface TraderSettings {
  /** The kill switch. Off (the default) means no runner pass, no LLM call, no post. */
  enabled: boolean;
  /** % of the existing bot pool enrolled as traders. */
  sharePct: number;
  /** New trader personas minted on top of the pool share. */
  personas: number;
  /** Traders who post about their trades. */
  posters: number;
  tierSloppyPct: number;
  tierAveragePct: number;
  tierSkilledPct: number;
  /** Orders one bot may place per minute. */
  botOrdersPerMin: number;
  /** Open orders one bot may hold. */
  maxOpenOrders: number;
  /** Largest position in one symbol, % of equity. */
  maxPositionPct: number;
  /** Orders (and cancels) all trader bots together may send per minute. */
  globalOrdersPerMin: number;
  /** LLM calls a day for strategies and trade posts together; 0 = automatic (2 x trader bots). */
  llmCallsPerDay: number;
}

export const DEFAULT_TRADER_SETTINGS: TraderSettings = {
  enabled: false,
  sharePct: 35,
  personas: 5,
  posters: 3,
  tierSloppyPct: 50,
  tierAveragePct: 35,
  tierSkilledPct: 15,
  botOrdersPerMin: 4,
  maxOpenOrders: 6,
  maxPositionPct: 25,
  globalOrdersPerMin: 120,
  llmCallsPerDay: 0,
};

type NumericKey = Exclude<keyof TraderSettings, 'enabled'>;
export const TRADER_SETTINGS_BOUNDS: Record<NumericKey, { min: number; max: number }> = {
  sharePct: { min: 0, max: 100 },
  personas: { min: 0, max: 20 },
  posters: { min: 0, max: 10 },
  tierSloppyPct: { min: 0, max: 100 },
  tierAveragePct: { min: 0, max: 100 },
  tierSkilledPct: { min: 0, max: 100 },
  botOrdersPerMin: { min: 1, max: 30 },
  maxOpenOrders: { min: 1, max: 20 },
  maxPositionPct: { min: 1, max: 100 },
  globalOrdersPerMin: { min: 1, max: 600 },
  llmCallsPerDay: { min: 0, max: 2000 },
};
export const TRADER_NUMERIC_FIELDS = Object.keys(TRADER_SETTINGS_BOUNDS) as NumericKey[];

/** At least this share of trader bots rests limit orders: liquidity is the point. */
export const LIQUIDITY_SHARE = 0.35;

/** Force every knob into bounds (a hand-edited row can never spin) and the tier mix to sum to 100. */
export function clampTraderSettings(s: TraderSettings): TraderSettings {
  const out = { ...s, enabled: Boolean(s.enabled) };
  for (const k of TRADER_NUMERIC_FIELDS) {
    const { min, max } = TRADER_SETTINGS_BOUNDS[k];
    const v = Number.isFinite(s[k]) ? Math.trunc(s[k]) : DEFAULT_TRADER_SETTINGS[k];
    out[k] = Math.min(max, Math.max(min, v));
  }
  if (out.tierSloppyPct + out.tierAveragePct + out.tierSkilledPct !== 100) {
    out.tierSloppyPct = DEFAULT_TRADER_SETTINGS.tierSloppyPct;
    out.tierAveragePct = DEFAULT_TRADER_SETTINGS.tierAveragePct;
    out.tierSkilledPct = DEFAULT_TRADER_SETTINGS.tierSkilledPct;
  }
  return out;
}

/** The daily LLM budget: the setting, or 2 per trader bot when it is 0. */
export function llmBudget(s: TraderSettings, traders: number): number {
  return s.llmCallsPerDay > 0 ? s.llmCallsPerDay : 2 * traders;
}

/** How many of the pool's bots trade. */
export function poolTraderCount(s: TraderSettings, poolSize: number): number {
  return Math.round((s.sharePct / 100) * poolSize);
}

/** A stable [0,1) number from a string and a salt (FNV-1a), so roster picks survive restarts. */
export function stableUnit(id: string, salt: string): number {
  let h = 0x811c9dc5;
  for (const ch of `${salt}:${id}`) {
    h ^= ch.charCodeAt(0);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h / 0x1_0000_0000;
}

export function byStableOrder(ids: readonly string[], salt: string): string[] {
  return [...ids].sort((a, b) => stableUnit(a, salt) - stableUnit(b, salt) || a.localeCompare(b));
}

/** Tiers by largest remainder over a stable shuffle: the mix is met as closely as whole bots allow. */
export function assignTiers(ids: readonly string[], s: TraderSettings): Map<string, Tier> {
  const n = ids.length;
  const shares: [Tier, number][] = [
    ['sloppy', s.tierSloppyPct],
    ['average', s.tierAveragePct],
    ['skilled', s.tierSkilledPct],
  ];
  const exact = shares.map(([t, p]) => [t, (p / 100) * n] as const);
  const counts = new Map<Tier, number>(exact.map(([t, x]) => [t, Math.floor(x)]));
  let left = n - [...counts.values()].reduce((a, b) => a + b, 0);
  for (const [t] of [...exact].sort((a, b) => (b[1] % 1) - (a[1] % 1))) {
    if (left-- <= 0) break;
    counts.set(t, counts.get(t)! + 1);
  }
  const out = new Map<string, Tier>();
  let i = 0;
  const order = byStableOrder(ids, 'tier');
  for (const t of TIERS) for (let k = 0; k < counts.get(t)!; k++) out.set(order[i++]!, t);
  return out;
}

/** The bots that must rest limit orders: at least {@link LIQUIDITY_SHARE} of them. */
export function liquidityRoles(ids: readonly string[]): Set<string> {
  return new Set(byStableOrder(ids, 'lp').slice(0, Math.ceil(ids.length * LIQUIDITY_SHARE)));
}

/** The UTC trading day a timestamp falls in, `YYYY-MM-DD`: strategies revise at most once per day. */
export function tradingDay(now: number): string {
  return new Date(now).toISOString().slice(0, 10);
}
